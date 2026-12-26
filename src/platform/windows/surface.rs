//! A child window whose pixels come from Brume. Windows keeps them: Brume has no copy.

use std::{cell::OnceCell, rc::Rc};

use brume_native::Rect;
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, ClientToScreen, DIB_RGB_COLORS, EndPaint, InvalidateRect, PAINTSTRUCT,
            SetDIBitsToDevice,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{
                ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
            },
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, Result, w},
};

use super::{
    capture,
    gesture::{gesture, late, menu_key},
    panel,
    reader::{self, Reader, USED},
};
use crate::platform::surface::{Button, Client, Pointer};

const CLASS_NAME: PCWSTR = w!("BrumeSurface");
/// The message that says that the mouse left. The crate has it with the controls, which are not used here.
const WM_MOUSELEAVE: u32 = 0x02a3;
/// Pixels drawn at once: a large window is drawn by bands, to use little memory.
const BAND: i32 = 512 * 1024;

const ALARM: usize = 1;

/// Asks a panel to draw itself.
const DRAW: u32 = WM_APP;

/// What belongs to a window.
struct State {
    client: Rc<dyn Client>,
    reader: OnceCell<Reader>,
    is_panel: bool,
}

pub struct Surface {
    hwnd: HWND,
    /// The window that a panel floats on.
    owner: Option<HWND>,
}

impl Surface {
    /// Creates a hidden surface in `parent`.
    pub fn create(parent: HWND, client: Rc<dyn Client>) -> Result<Self> {
        let style = WS_CHILD | WS_CLIPSIBLINGS;
        let hwnd = create(parent, client, WINDOW_EX_STYLE(0), style)?;
        Ok(Self { hwnd, owner: None })
    }

    /// Creates a hidden surface that floats above everything in `owner`. The graphics card draws the page above what
    /// is painted in the window, wherever it is in its order. What nobody drew on a panel stays transparent.
    pub fn create_panel(owner: HWND, client: Rc<dyn Client>) -> Result<Self> {
        let style = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let hwnd = create(owner, client, style, WS_POPUP)?;
        capture::watch(hwnd);
        Ok(Self {
            hwnd,
            owner: Some(owner),
        })
    }

    /// `area` is in pixels of the inside of the window.
    pub fn set_bounds(&self, area: Rect) {
        let mut corner = POINT {
            x: area.left,
            y: area.top,
        };
        // SAFETY: plain calls on our own windows.
        unsafe {
            if let Some(owner) = self.owner {
                let _ = ClientToScreen(owner, &raw mut corner);
            }
            let _ = SetWindowPos(
                self.hwnd,
                None,
                corner.x,
                corner.y,
                area.width(),
                area.height(),
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    /// What receives the keys.
    pub const fn widget(&self) -> HWND {
        self.hwnd
    }

    pub fn focus(&self) {
        // SAFETY: plain call on our own window.
        let _ = unsafe { SetFocus(Some(self.hwnd)) };
    }

    /// Calls `Client::rang` once, after this time. Replaces the former alarm.
    pub fn set_alarm(&self, milliseconds: Option<u32>) {
        // SAFETY: plain calls on our own window, without a callback.
        unsafe {
            match milliseconds {
                Some(time) => {
                    SetTimer(Some(self.hwnd), ALARM, time, None);
                }
                None => {
                    let _ = KillTimer(Some(self.hwnd), ALARM);
                }
            }
        }
    }

    pub fn set_visible(&self, visible: bool) {
        if visible && self.owner.is_some() {
            // It would first show what it had the last time.
            draw_panel(self.hwnd);
        }
        let command = if visible { SW_SHOWNA } else { SW_HIDE };
        // SAFETY: plain call on our own window.
        let _ = unsafe { ShowWindow(self.hwnd, command) };
    }

    /// Whether the mouse stops here, or goes to what is under it. Only for a panel.
    pub fn set_reachable(&self, is_reachable: bool) {
        panel::set_reachable(self.hwnd, is_reachable);
    }

    pub fn raise(&self) {
        // SAFETY: plain call on our own window.
        let _ = unsafe {
            SetWindowPos(
                self.hwnd,
                Some(HWND_TOP),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        };
    }

    /// What can be used here may have changed.
    pub fn describe(&self) {
        if let Some(state) = state_of(self.hwnd)
            && let Some(reader) = state.reader.get()
        {
            reader.follow(&*state.client);
        }
    }

    /// Asks for a part to be drawn again, once the current events are handled.
    pub fn invalidate(&self, area: Rect) {
        if self.owner.is_some() {
            // SAFETY: plain call on our own window. The message has nothing to free.
            let _ = unsafe { PostMessageW(Some(self.hwnd), DRAW, WPARAM(0), LPARAM(0)) };
            return;
        }
        let area = RECT {
            left: area.left,
            top: area.top,
            right: area.right,
            bottom: area.bottom,
        };
        // SAFETY: plain call on our own window.
        let _ = unsafe { InvalidateRect(Some(self.hwnd), Some(&raw const area), false) };
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        capture::forget(self.hwnd);
        // SAFETY: the window was created by `create` on this thread.
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

fn create(
    parent: HWND,
    client: Rc<dyn Client>,
    look: WINDOW_EX_STYLE,
    style: WINDOW_STYLE,
) -> Result<HWND> {
    let state = Rc::new(State {
        client,
        reader: OnceCell::new(),
        is_panel: style == WS_POPUP,
    });
    let given = Box::into_raw(Box::new(state.clone()));
    // SAFETY: the class has a valid static name and a procedure with the expected signature. The window owns `given`
    // until `WM_NCDESTROY`, which takes it back, also when the creation is refused.
    let hwnd = unsafe {
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS_NAME,
            ..Default::default()
        });
        CreateWindowExW(
            look,
            CLASS_NAME,
            None,
            style,
            0,
            0,
            0,
            0,
            Some(parent),
            None,
            Some(instance),
            Some(given.cast_const().cast()),
        )?
    };
    let _ = state.reader.set(Reader::new(hwnd));
    Ok(hwnd)
}

fn state_of(hwnd: HWND) -> Option<Rc<State>> {
    // SAFETY: the pointer is the one of `create`, alive until `WM_NCDESTROY` clears it. The copy keeps the state
    // alive while the client answers, even if it destroys the window.
    unsafe {
        let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Rc<State>;
        state.as_ref().cloned()
    }
}

fn client_of(hwnd: HWND) -> Option<Rc<dyn Client>> {
    state_of(hwnd).map(|state| state.client.clone())
}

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
            // SAFETY: the pointer comes from `Box::into_raw` in `create`, and is only taken back here.
            unsafe {
                let client = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut Rc<State>;
                if !client.is_null() {
                    drop(Box::from_raw(client));
                }
            }
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_TIMER if w.0 == ALARM => {
            // SAFETY: plain call on our own window. The timer would ring again.
            let _ = unsafe { KillTimer(Some(hwnd), ALARM) };
            if let Some(client) = client_of(hwnd) {
                client.rang();
            }
            return LRESULT(0);
        }
        DRAW => {
            let mut other = MSG::default();
            // SAFETY: plain call with a valid structure. One drawing answers everything that was asked meanwhile.
            while unsafe { PeekMessageW(&raw mut other, Some(hwnd), DRAW, DRAW, PM_REMOVE) }
                .as_bool()
            {}
            draw_panel(hwnd);
            return LRESULT(0);
        }
        WM_GETOBJECT => {
            let answer = state_of(hwnd).and_then(|state| {
                let reader = state.reader.get()?;
                reader.answer(w, l, &*state.client)
            });
            if let Some(answer) = answer {
                return answer;
            }
        }
        USED => {
            if let Some(client) = client_of(hwnd) {
                reader::follow_use(&*client, w, l);
            }
            return LRESULT(0);
        }
        WM_SETFOCUS | WM_KILLFOCUS => {
            if let Some(state) = state_of(hwnd) {
                if let Some(reader) = state.reader.get() {
                    reader.has_keyboard(message == WM_SETFOCUS);
                }
                if message == WM_KILLFOCUS {
                    state.client.lost_keyboard();
                }
            }
        }
        WM_KEYDOWN | WM_CHAR => {
            if let (Some(key), Some(client)) = (menu_key(message, w.0 as u32), client_of(hwnd))
                && client.key(key, late())
            {
                return LRESULT(0);
            }
        }
        // The user keeps typing in the window while the mouse is used on a panel.
        WM_MOUSEACTIVATE if state_of(hwnd).is_some_and(|state| state.is_panel) => {
            panel::bring_owner_to_front(hwnd);
            return LRESULT(MA_NOACTIVATE as isize);
        }
        WM_PAINT => {
            paint(hwnd);
            return LRESULT(0);
        }
        _ => {
            if let Some(event) = pointer(hwnd, message, w, l) {
                if let Some(client) = client_of(hwnd) {
                    client.pointer(event, gesture());
                }
                if matches!(event, Pointer::Released(..)) {
                    // Only now: it says at once that the mouse is lost.
                    // SAFETY: plain call.
                    let _ = unsafe { ReleaseCapture() };
                }
                return LRESULT(0);
            }
        }
    }
    // SAFETY: forwards the parameters received from the system.
    unsafe { DefWindowProcW(hwnd, message, w, l) }
}

fn pointer(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> Option<Pointer> {
    // Both are signed: the mouse can be outside while a button is held.
    let (x, y) = (
        i32::from(l.0 as u16 as i16),
        i32::from((l.0 >> 16) as u16 as i16),
    );
    let pressed = |button| {
        // SAFETY: plain call on our own window. The end of the press comes here even from outside.
        unsafe { SetCapture(hwnd) };
        Pointer::Pressed(button, x, y)
    };
    Some(match message {
        WM_MOUSEMOVE => {
            let mut wanted = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            // SAFETY: the structure is valid during the call.
            let _ = unsafe { TrackMouseEvent(&raw mut wanted) };
            Pointer::Moved(x, y)
        }
        WM_MOUSELEAVE => Pointer::Left,
        WM_CAPTURECHANGED => Pointer::Lost,
        WM_LBUTTONDOWN => pressed(Button::Left),
        WM_LBUTTONUP => Pointer::Released(Button::Left, x, y),
        WM_MBUTTONDOWN => pressed(Button::Middle),
        WM_MBUTTONUP => Pointer::Released(Button::Middle, x, y),
        WM_RBUTTONDOWN => pressed(Button::Right),
        WM_RBUTTONUP => Pointer::Released(Button::Right, x, y),
        WM_MOUSEWHEEL => {
            let turned = f64::from((w.0 >> 16) as u16 as i16) / f64::from(WHEEL_DELTA);
            Pointer::Wheel(-turned)
        }
        _ => return None,
    })
}

fn paint(hwnd: HWND) {
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: called for `WM_PAINT` only, with a structure that is valid until `EndPaint`.
    let context = unsafe { BeginPaint(hwnd, &raw mut paint) };
    let lost = paint.rcPaint;
    let width = lost.right - lost.left;
    if let (Some(client), true) = (client_of(hwnd), width > 0) {
        let lines = (BAND / width).max(1);
        let mut pixels = Vec::new();
        let mut top = lost.top;
        while top < lost.bottom {
            let area = Rect::new(lost.left, top, lost.right, lost.bottom.min(top + lines));
            pixels.clear();
            pixels.resize((width * area.height()) as usize, 0);
            client.draw(area, &mut pixels);
            let info = panel::format(width, area.height());
            // SAFETY: `pixels` holds as many lines and columns as `info` says.
            unsafe {
                SetDIBitsToDevice(
                    context,
                    area.left,
                    area.top,
                    width as u32,
                    area.height() as u32,
                    0,
                    0,
                    0,
                    area.height() as u32,
                    pixels.as_ptr().cast(),
                    &raw const info,
                    DIB_RGB_COLORS,
                );
            }
            top = area.bottom;
        }
    }
    // SAFETY: ends what `BeginPaint` started.
    let _ = unsafe { EndPaint(hwnd, &raw const paint) };
}

fn draw_panel(hwnd: HWND) {
    if let Some(client) = client_of(hwnd) {
        panel::draw(hwnd, &*client);
    }
}
