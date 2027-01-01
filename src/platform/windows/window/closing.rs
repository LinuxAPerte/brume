//! Tells a person who closes the window from a program that imitates them: the engine sends the same message as the
//! cross when an extension closes the window of a tab.

use windows::Win32::{
    Foundation::{HWND, POINT},
    UI::WindowsAndMessaging::{
        GetCursorPos, GetForegroundWindow, GetShellWindow, GetWindowThreadProcessId,
        WindowFromPoint,
    },
};

/// The cross of Brume and Alt+F4 never come this way. What is left is the taskbar and its thumbnails, which belong to the
/// process of the shell, under the pointer or with the keyboard.
pub fn is_from_the_shell() -> bool {
    let mut pointer = POINT::default();
    // SAFETY: plain queries, and `pointer` outlives the call.
    let (shell, places) = unsafe {
        let _ = GetCursorPos(&mut pointer);
        (
            GetShellWindow(),
            [WindowFromPoint(pointer), GetForegroundWindow()],
        )
    };
    let shell = process_of(shell);
    shell != 0 && places.into_iter().any(|window| process_of(window) == shell)
}

/// Zero without a window.
fn process_of(window: HWND) -> u32 {
    let mut process = 0;
    // SAFETY: `process` outlives the call.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process
}
