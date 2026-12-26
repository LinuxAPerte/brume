//! The keys of the field, before the control of Windows sees them.

use brume_native::{FieldKey, one_line};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{
                GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_MENU, VK_RETURN,
                VK_SHIFT, VK_TAB, VK_UP,
            },
            Shell::DefSubclassProc,
            WindowsAndMessaging::{SendMessageW, WM_CHAR, WM_KEYDOWN, WM_PASTE, WM_SYSKEYDOWN},
        },
    },
    core::HSTRING,
};

use super::{super::clipboard, State, text_of};

/// A message of the control that the crate lacks.
const EM_REPLACESEL: u32 = 0xc2;

/// The keys that the list uses, before the control sees them.
pub(super) extern "system" fn keys(
    edit: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    _id: usize,
    state: usize,
) -> LRESULT {
    const TAB: usize = 0x09;
    const NEW_LINE: usize = 0x0a;
    const RETURN: usize = 0x0d;
    const ESCAPE: usize = 0x1b;
    // An input method that uses a key gives it another code.
    if message == WM_KEYDOWN || message == WM_SYSKEYDOWN {
        // SAFETY: the state belongs to the window around this control.
        let writer = unsafe { (*(state as *const State)).writer.clone() };
        // SAFETY: plain query of the keyboard.
        let held = |key: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(key.0)) } < 0;
        let key = match VIRTUAL_KEY(w.0 as u16) {
            VK_UP => Some(FieldKey::Up),
            VK_DOWN => Some(FieldKey::Down),
            VK_ESCAPE => Some(FieldKey::Escape),
            VK_TAB if held(VK_CONTROL) => None,
            VK_TAB if held(VK_SHIFT) => Some(FieldKey::Previous),
            VK_TAB => Some(FieldKey::Next),
            VK_RETURN => Some(FieldKey::Enter {
                control: held(VK_CONTROL),
                alt: held(VK_MENU),
                shift: held(VK_SHIFT),
            }),
            _ => None,
        };
        if key.is_some_and(|key| writer.key(key, &text_of(edit))) {
            return LRESULT(0);
        }
    }
    // The control would only keep the first line. Its own menu and the keys all come here.
    if message == WM_PASTE
        && let Some(text) = clipboard::text().and_then(|text| one_line(&text))
    {
        let text = HSTRING::from(text);
        // SAFETY: plain call on our own window, which can undo it. The text is read during the call.
        unsafe {
            SendMessageW(
                edit,
                EM_REPLACESEL,
                Some(WPARAM(1)),
                Some(LPARAM(text.as_ptr() as isize)),
            );
        }
        return LRESULT(0);
    }
    // The control would beep.
    if message == WM_CHAR && matches!(w.0, TAB | NEW_LINE | RETURN | ESCAPE) {
        return LRESULT(0);
    }
    // SAFETY: forwards the untouched arguments of the message.
    unsafe { DefSubclassProc(edit, message, w, l) }
}
