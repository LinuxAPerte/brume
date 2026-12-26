//! The keys that Windows numbers, and those that the windows of Brume itself receive.

use std::rc::Rc;

use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Input::KeyboardAndMouse::*,
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            MSG, PM_NOREMOVE, PM_REMOVE, PeekMessageW, WM_CHAR, WM_DEADCHAR, WM_KEYDOWN,
            WM_NCDESTROY, WM_SYSCHAR, WM_SYSDEADCHAR, WM_SYSKEYDOWN,
        },
    },
};

use crate::engine::{Key, KeyPress, ViewClient};

const SUBCLASS: usize = 2;
/// The same for a window where nothing can be written.
const DOOR: usize = 3;

/// A key that is pressed now, with what is held at the same time.
pub fn press(code: u32) -> KeyPress {
    // SAFETY: plain query of the keyboard.
    let held = |key: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(key.0)) } < 0;
    KeyPress {
        key: read(code),
        control: held(VK_CONTROL),
        shift: held(VK_SHIFT),
        alt: held(VK_MENU),
    }
}

/// Hears the shortcuts of the browser while `window` has the keyboard. It must belong to this thread.
pub fn listen_to_keys(window: HWND, client: &Rc<dyn ViewClient>) {
    listen(window, SUBCLASS, client);
}

/// The same for a window that has the keyboard before what is inside: nothing would hear the letters either.
pub fn listen_at_the_door(window: HWND, client: &Rc<dyn ViewClient>) {
    listen(window, DOOR, client);
}

fn listen(window: HWND, kind: usize, client: &Rc<dyn ViewClient>) {
    let owned = Box::into_raw(Box::new(client.clone()));
    // SAFETY: the window owns `owned` until `WM_NCDESTROY`, which gives it back.
    unsafe {
        if !SetWindowSubclass(window, Some(hear), kind, owned as usize).as_bool() {
            drop(Box::from_raw(owned));
        }
    }
}

extern "system" fn hear(
    window: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    kind: usize,
    client: usize,
) -> LRESULT {
    let client = client as *mut Rc<dyn ViewClient>;
    match message {
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            // SAFETY: alive until `WM_NCDESTROY`. The copy stays while the client answers, even if the window goes.
            let client = unsafe { (*client).clone() };
            let press = press(w.0 as u32);
            let was_down = l.0 >> 30 & 1 == 1;
            let is_handled = if was_down {
                client.repeated_shortcut(press)
            } else {
                client.shortcut(press)
            };
            if is_handled {
                forget_character(window);
                return LRESULT(0);
            }
            // The key and its letter are only one thing for the engine.
            if kind == DOOR && coming_letter(window).is_some_and(|letter| client.typed(letter)) {
                forget_character(window);
                return LRESULT(0);
            }
        }
        // A letter that was made with several keys.
        WM_CHAR if kind == DOOR => {
            // SAFETY: see above.
            let client = unsafe { (*client).clone() };
            if letter(w).is_some_and(|letter| client.typed(letter)) {
                return LRESULT(0);
            }
        }
        // SAFETY: the pointer comes from `listen_to_keys`, and is given back once.
        WM_NCDESTROY => unsafe {
            let _ = RemoveWindowSubclass(window, Some(hear), kind);
            drop(Box::from_raw(client));
        },
        _ => {}
    }
    // SAFETY: forwards the untouched arguments of the message.
    unsafe { DefSubclassProc(window, message, w, l) }
}

fn letter(code: WPARAM) -> Option<char> {
    char::from_u32(code.0 as u32).filter(|letter| !letter.is_control())
}

/// Windows puts the letter of a key behind it in the queue.
fn coming_letter(window: HWND) -> Option<char> {
    let mut message = MSG::default();
    // SAFETY: only looks at the messages of this window.
    let is_there = unsafe {
        PeekMessageW(
            &raw mut message,
            Some(window),
            WM_CHAR,
            WM_CHAR,
            PM_NOREMOVE,
        )
    };
    is_there.as_bool().then(|| letter(message.wParam))?
}

/// The character of a shortcut is already on its way: it would make Windows beep.
fn forget_character(window: HWND) {
    let mut message = MSG::default();
    for (first, last) in [(WM_CHAR, WM_DEADCHAR), (WM_SYSCHAR, WM_SYSDEADCHAR)] {
        // SAFETY: only takes messages of this window out of the queue.
        let _ = unsafe { PeekMessageW(&raw mut message, Some(window), first, last, PM_REMOVE) };
    }
}

pub fn read(code: u32) -> Key {
    match VIRTUAL_KEY(code as u16) {
        // Windows gives them the codes of their characters.
        VIRTUAL_KEY(letter @ 0x41..=0x5a) => Key::Letter(char::from(letter as u8)),
        VIRTUAL_KEY(digit @ 0x30..=0x39) => Key::Digit((digit - VK_0.0) as u8),
        VK_NUMPAD0 => Key::Digit(0),
        VIRTUAL_KEY(function @ 0x70..=0x7b) => Key::Function((function - VK_F1.0) as u8 + 1),
        VK_TAB => Key::Tab,
        VK_ESCAPE => Key::Escape,
        VK_PRIOR => Key::PageUp,
        VK_NEXT => Key::PageDown,
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        VK_OEM_PLUS | VK_ADD => Key::Plus,
        VK_OEM_MINUS | VK_SUBTRACT => Key::Minus,
        VK_OEM_COMMA => Key::Comma,
        _ => Key::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_their_name() {
        for (code, key) in [
            (VK_A, Key::Letter('A')),
            (VK_Z, Key::Letter('Z')),
            (VK_0, Key::Digit(0)),
            (VK_9, Key::Digit(9)),
            (VK_NUMPAD0, Key::Digit(0)),
            (VK_NUMPAD1, Key::Other),
            (VK_F1, Key::Function(1)),
            (VK_F12, Key::Function(12)),
            (VK_SHIFT, Key::Other),
        ] {
            assert_eq!(read(u32::from(code.0)), key, "{code:?}");
        }
    }
}
