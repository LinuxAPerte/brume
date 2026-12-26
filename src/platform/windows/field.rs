//! A line where the user writes: the edit control of Windows, in a window of its own that gives it its colours.

#[path = "field_keys.rs"]
mod keys;
#[path = "field_letters.rs"]
mod letters;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use brume_native::Field;
use windows::{
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            ClientToScreen, CreateSolidBrush, DeleteObject, FillRect, HBRUSH, HDC, HFONT,
            InvalidateRect, SetBkColor, SetTextColor,
        },
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            LibraryLoader::GetModuleHandleW,
        },
        UI::{
            Accessibility::{CAccPropServices, IAccPropServices, PROPID_ACC_NAME},
            Controls::EM_SETCUEBANNER,
            Input::KeyboardAndMouse::SetFocus,
            Shell::SetWindowSubclass,
            WindowsAndMessaging::*,
        },
    },
    core::{HSTRING, PCWSTR, Result, w},
};

use self::keys::keys;
use super::capture;
use crate::platform::field::Writer;

const CLASS_NAME: PCWSTR = w!("BrumeField");
/// Messages of the control that the crate lacks.
const EM_SETSEL: u32 = 0xb1;
const EM_REPLACESEL: u32 = 0xc2;
const EM_SETMARGINS: u32 = 0xd3;
const EM_SETPASSWORDCHAR: u32 = 0xcc;
const SUBCLASS: usize = 1;

struct State {
    writer: Rc<dyn Writer>,
    edit: Cell<HWND>,
    /// Brume writes in the field itself.
    is_filling: Cell<bool>,
    ink: Cell<COLORREF>,
    behind: Cell<COLORREF>,
    brush: Cell<HBRUSH>,
    font: Cell<HFONT>,
}

pub struct TextField {
    parent: HWND,
    host: HWND,
    is_floating: Cell<bool>,
    state: Rc<State>,
    shown: RefCell<Option<Field>>,
}

/// Tells whether this window is the field, above a page of `owner`.
pub fn is_above_page(hwnd: HWND, owner: HWND) -> bool {
    let mut class = [0; 32];
    // SAFETY: plain queries, with a buffer as long as said. A window that is gone has neither an owner nor a class.
    unsafe {
        let length = GetClassNameW(hwnd, &mut class) as usize;
        class[..length] == *CLASS_NAME.as_wide()
            && GetWindow(hwnd, GW_OWNER).is_ok_and(|it| it == owner)
    }
}

impl TextField {
    /// Creates a hidden field in `parent`.
    pub fn create(parent: HWND, writer: Rc<dyn Writer>) -> Result<Self> {
        letters::give();
        let state = Rc::new(State {
            writer,
            edit: Cell::default(),
            is_filling: Cell::default(),
            ink: Cell::default(),
            behind: Cell::default(),
            brush: Cell::default(),
            font: Cell::default(),
        });
        let owned = Box::into_raw(Box::new(state.clone()));
        // SAFETY: the class has a valid static name and a procedure with the expected signature. The window
        // owns `owned` until `WM_NCDESTROY`, which gives it back.
        let host = unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                hCursor: LoadCursorW(None, IDC_IBEAM)?,
                lpszClassName: CLASS_NAME,
                ..Default::default()
            });
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASS_NAME,
                w!(""),
                WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
                0,
                0,
                0,
                0,
                Some(parent),
                None,
                Some(instance),
                Some(owned.cast_const().cast()),
            )?
        };
        // SAFETY: the class belongs to the system. The control lives as long as `host`, which owns the state that
        // the subclass reads.
        unsafe {
            let edit = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("EDIT"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                0,
                0,
                0,
                0,
                Some(host),
                None,
                None,
                None,
            )?;
            state.edit.set(edit);
            let _ = SetWindowSubclass(edit, Some(keys), SUBCLASS, Rc::as_ptr(&state) as usize);
        }
        capture::watch(host);
        Ok(Self {
            parent,
            host,
            is_floating: Cell::default(),
            state,
            shown: RefCell::default(),
        })
    }

    /// What receives the keys.
    pub fn widget(&self) -> HWND {
        self.state.edit.get()
    }

    /// Shows the field, or hides it. A new one has all its text selected, and takes the keyboard.
    pub fn show(&self, field: Option<&Field>) {
        let former = self.shown.replace(field.cloned());
        if former.as_ref() == field {
            return;
        }
        let Some(field) = field else {
            // SAFETY: plain call on our own window.
            let _ = unsafe { ShowWindow(self.host, SW_HIDE) };
            // It can be a password.
            return self.write("");
        };
        // The text that the user writes comes back with each letter.
        let is_same = former.as_ref().is_some_and(|former| {
            let text = field.text.clone();
            *field
                == Field {
                    text,
                    ..former.clone()
                }
        });
        if former
            .as_ref()
            .is_none_or(|former| former.name != field.name)
        {
            say_name(self.state.edit.get(), &field.name);
        }
        if !is_same {
            self.float(field.is_above_page);
            self.place(field);
        }
        if former.is_none_or(|former| former.turn != field.turn) {
            self.fill(field);
        }
    }

    /// Above the page, only a window of its own is seen: the graphics card draws the page over what is in the window.
    fn float(&self, is_floating: bool) {
        if self.is_floating.replace(is_floating) == is_floating {
            return;
        }
        // SAFETY: plain calls on our own windows. Windows wants the parent changed while the window is a child.
        unsafe {
            let _ = ShowWindow(self.host, SW_HIDE);
            let style = WINDOW_STYLE(GetWindowLongPtrW(self.host, GWL_STYLE) as u32);
            let change = |style: WINDOW_STYLE| {
                SetWindowLongPtrW(self.host, GWL_STYLE, style.0 as isize);
            };
            if is_floating {
                let _ = SetParent(self.host, None);
                change(style & !WS_CHILD | WS_POPUP);
                SetWindowLongPtrW(self.host, GWLP_HWNDPARENT, self.parent.0 as isize);
            } else {
                SetWindowLongPtrW(self.host, GWLP_HWNDPARENT, 0);
                change(style & !WS_POPUP | WS_CHILD);
                let _ = SetParent(self.host, Some(self.parent));
            }
        }
        capture::follow(self.host);
    }

    /// Gives it the keyboard, and leaves the text as it is.
    pub fn focus(&self) {
        // SAFETY: plain call on our own window.
        let _ = unsafe { SetFocus(Some(self.state.edit.get())) };
    }

    /// Writes a letter in place of what is selected, as if it was typed here.
    pub fn insert(&self, letter: char) {
        let text = HSTRING::from(letter.to_string());
        let (can_undo, text) = (WPARAM(1), LPARAM(text.as_ptr() as isize));
        // SAFETY: plain call on our own window; the text is read during the call.
        unsafe {
            SendMessageW(
                self.state.edit.get(),
                EM_REPLACESEL,
                Some(can_undo),
                Some(text),
            )
        };
    }

    /// A field above the page is a window of its own, which does not follow by itself. What was put above it leaves too.
    pub fn follow(&self) {
        if let Some(field) = self.shown.borrow().as_ref() {
            self.place(field);
        }
    }

    /// Changes the text without telling the interface.
    fn write(&self, text: &str) {
        self.state.is_filling.set(true);
        // SAFETY: plain call on our own window; the text is read during the call.
        let _ = unsafe { SetWindowTextW(self.state.edit.get(), &HSTRING::from(text)) };
        self.state.is_filling.set(false);
    }

    fn fill(&self, field: &Field) {
        let edit = self.state.edit.get();
        let hint = HSTRING::from(&field.hint);
        // The former text can be a password: it leaves before its dots do.
        self.write("");
        // SAFETY: plain call on our own window.
        unsafe {
            // Windows then refuses to copy it too.
            let dot = if field.is_secret { u32::from('•') } else { 0 };
            SendMessageW(edit, EM_SETPASSWORDCHAR, Some(WPARAM(dot as usize)), None);
        }
        self.write(&field.text);
        // SAFETY: plain calls on our own windows; the hint is read during the call.
        unsafe {
            SendMessageW(
                edit,
                EM_SETCUEBANNER,
                Some(WPARAM(1)),
                Some(LPARAM(hint.as_ptr() as isize)),
            );
            let _ = ShowWindow(self.host, SW_SHOWNA);
            let _ = SetFocus(Some(edit));
            SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
    }

    fn place(&self, field: &Field) {
        let (width, height) = (field.area.width(), field.area.height());
        let line = letters::line(field);
        let mut corner = POINT {
            x: field.area.left,
            y: field.area.top,
        };
        let state = &self.state;
        state.ink.set(color(field.ink));
        state.behind.set(color(field.behind));
        // SAFETY: plain calls on our own windows. The former font and brush are deleted once nothing uses them.
        unsafe {
            let edit = state.edit.get();
            if self.is_floating.get() {
                let _ = ClientToScreen(self.parent, &raw mut corner);
            }
            let _ = SetWindowPos(
                self.host,
                Some(HWND_TOP),
                corner.x,
                corner.y,
                width,
                height,
                SWP_NOACTIVATE,
            );
            let _ = SetWindowPos(
                edit,
                None,
                0,
                (height - line) / 2,
                width,
                line,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
            let font = letters::of(field);
            SendMessageW(edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), None);
            SendMessageW(
                edit,
                EM_SETMARGINS,
                Some(WPARAM((EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize)),
                Some(LPARAM(0)),
            );
            let _ = DeleteObject(state.font.replace(font).into());
            let brush = CreateSolidBrush(state.behind.get());
            let _ = DeleteObject(state.brush.replace(brush).into());
            let _ = InvalidateRect(Some(self.host), None, true);
        }
    }
}

impl Drop for TextField {
    fn drop(&mut self) {
        capture::forget(self.host);
        // SAFETY: our own window, destroyed once with its control. Nothing uses the font and the brush after it.
        unsafe {
            let _ = DestroyWindow(self.host);
            let _ = DeleteObject(self.state.font.take().into());
            let _ = DeleteObject(self.state.brush.take().into());
        }
    }
}

/// Windows writes the red in the lowest byte.
const fn color(color: u32) -> COLORREF {
    COLORREF((color & 0xff) << 16 | color & 0xff00 | color >> 16 & 0xff)
}

fn state_of(hwnd: HWND) -> Option<Rc<State>> {
    // SAFETY: the pointer is the one of `create`, alive until `WM_NCDESTROY` clears it.
    unsafe {
        let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Rc<State>;
        state.as_ref().cloned()
    }
}

fn text_of(edit: HWND) -> String {
    // SAFETY: plain queries on our own window, with a buffer as long as said.
    unsafe {
        let mut text = vec![0; GetWindowTextLengthW(edit) as usize + 1];
        let length = GetWindowTextW(edit, &mut text);
        String::from_utf16_lossy(&text[..length as usize])
    }
}

/// The window around the control, which tells it what happens.
extern "system" fn procedure(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_NCCREATE => {
            // SAFETY: the system guarantees the structure during this message.
            unsafe {
                let created = &*(l.0 as *const CREATESTRUCTW);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, created.lpCreateParams as isize);
            }
        }
        WM_NCDESTROY => {
            // SAFETY: the pointer comes from `Box::into_raw` in `create` and is given back once.
            unsafe {
                let state = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut Rc<State>;
                if !state.is_null() {
                    drop(Box::from_raw(state));
                }
            }
        }
        WM_COMMAND => {
            let Some(state) = state_of(hwnd) else {
                return LRESULT(0);
            };
            match (w.0 >> 16) as u32 {
                EN_CHANGE if !state.is_filling.get() => {
                    state.writer.wrote(&text_of(state.edit.get()));
                }
                EN_KILLFOCUS => state.left(),
                _ => {}
            }
            return LRESULT(0);
        }
        WM_CTLCOLOREDIT => {
            if let Some(state) = state_of(hwnd) {
                let context = HDC(w.0 as *mut _);
                // SAFETY: the context belongs to this message.
                unsafe {
                    SetTextColor(context, state.ink.get());
                    SetBkColor(context, state.behind.get());
                }
                return LRESULT(state.brush.get().0 as isize);
            }
        }
        WM_ERASEBKGND => {
            if let Some(state) = state_of(hwnd) {
                let mut area = RECT::default();
                // SAFETY: the context belongs to this message, and the brush to the state.
                unsafe {
                    let _ = GetClientRect(hwnd, &mut area);
                    FillRect(HDC(w.0 as *mut _), &raw const area, state.brush.get());
                }
                return LRESULT(1);
            }
        }
        // Above the page, the field is the active window: the one of Brume follows what comes and goes.
        WM_ACTIVATE => {
            // SAFETY: plain calls on our own windows, with the untouched arguments of the message.
            unsafe {
                if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
                    SendMessageW(owner, WM_ACTIVATE, Some(w), Some(l));
                }
            }
        }
        // The place around the line belongs to the field too.
        WM_LBUTTONDOWN => {
            if let Some(state) = state_of(hwnd) {
                // SAFETY: plain call on our own window.
                let _ = unsafe { SetFocus(Some(state.edit.get())) };
            }
            return LRESULT(0);
        }
        _ => {}
    }
    // SAFETY: forwards the untouched arguments of the message.
    unsafe { DefWindowProcW(hwnd, message, w, l) }
}

/// Tells the screen readers what the field is for: no label of the system is next to it.
fn say_name(edit: HWND, name: &str) {
    let name = HSTRING::from(name);
    // SAFETY: plain calls on our own window. The text is copied during the call.
    let _ = unsafe {
        CoCreateInstance::<_, IAccPropServices>(&CAccPropServices, None, CLSCTX_INPROC_SERVER)
            .and_then(|services| {
                let part = (OBJID_CLIENT.0 as u32, CHILDID_SELF);
                services.SetHwndPropStr(edit, part.0, part.1, PROPID_ACC_NAME, &name)
            })
    };
}

impl State {
    fn left(&self) {
        // SAFETY: plain query. Another window has the keyboard for a moment: the field finds it again.
        let is_active = unsafe {
            let (front, own) = (GetForegroundWindow(), GetAncestor(self.edit.get(), GA_ROOT));
            front == own || GetWindow(own, GW_OWNER).is_ok_and(|owner| owner == front)
        };
        if is_active {
            self.writer.left();
        }
    }
}
