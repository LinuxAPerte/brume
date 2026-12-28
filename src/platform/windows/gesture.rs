//! The keys and the times of what the user does on a surface.

use brume_native::MenuKey;
use windows::Win32::{
    System::SystemInformation::GetTickCount,
    UI::{
        Input::KeyboardAndMouse::{
            GetKeyState, VIRTUAL_KEY, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_RETURN,
            VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
        },
        WindowsAndMessaging::{GetMessageExtraInfo, GetMessageTime, WM_CHAR},
    },
};

use crate::platform::surface::{Gesture, lateness};

/// Of the message that is being read. Both times come from the same clock.
pub fn late() -> u32 {
    // SAFETY: plain calls.
    let (now, gesture) = unsafe { (GetTickCount(), GetMessageTime()) };
    lateness(now, gesture.cast_unsigned())
}

/// Of the message of the mouse that is being read.
pub fn gesture() -> Gesture {
    /// What Windows writes in the messages that it makes from a touch screen. A pen has the same without the last bit.
    const FINGER: u32 = 0xff51_5780;
    // SAFETY: plain call.
    let source = unsafe { GetMessageExtraInfo() }.0 as u32;
    Gesture {
        lateness: late(),
        is_finger: source & 0xffff_ff80 == FINGER,
    }
}

pub fn menu_key(message: u32, code: u32) -> Option<MenuKey> {
    if message == WM_CHAR {
        // The other keys also give a character, which says nothing more.
        let letter = char::from_u32(code).filter(|letter| !letter.is_control() && *letter != ' ');
        return letter.map(MenuKey::Letter);
    }
    Some(match VIRTUAL_KEY(code as u16) {
        VK_UP => MenuKey::Up,
        VK_DOWN => MenuKey::Down,
        VK_RIGHT => MenuKey::Right,
        VK_LEFT => MenuKey::Left,
        VK_HOME => MenuKey::First,
        VK_END => MenuKey::Last,
        VK_RETURN | VK_SPACE => MenuKey::Enter,
        VK_ESCAPE => MenuKey::Close,
        // SAFETY: plain call.
        VK_TAB if unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0 => MenuKey::Previous,
        VK_TAB => MenuKey::Next,
        _ => return None,
    })
}
