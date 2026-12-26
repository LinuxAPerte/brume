//! The keys of a real keyboard: Windows gives each one to whatever has the keyboard when it is read, and remembers what was held
//! with it. They go to the program in front of the screen, whatever it is: never on the computer of somebody.
#![allow(unsafe_code)]

use std::{
    env,
    mem::size_of,
    thread,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{
                INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
                MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VIRTUAL_KEY,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClassNameW,
                GetForegroundWindow, MSG, PM_REMOVE, PeekMessageW, RegisterClassW,
                TranslateMessage, WINDOW_EX_STYLE, WM_CHAR, WNDCLASSW, WS_OVERLAPPEDWINDOW,
                WS_VISIBLE,
            },
        },
    },
    core::w,
};

#[derive(Clone, Copy)]
pub enum Stroke {
    Down(VIRTUAL_KEY),
    Up(VIRTUAL_KEY),
}

/// The key, with others held.
pub fn chord(held: &[VIRTUAL_KEY], key: VIRTUAL_KEY) -> Vec<Stroke> {
    let down = held.iter().chain([&key]).map(|key| Stroke::Down(*key));
    let up = [&key].into_iter().chain(held.iter().rev());
    down.chain(up.map(|key| Stroke::Up(*key))).collect()
}

/// Ends the test anywhere but on a machine of GitHub that is there for it.
pub fn check_the_machine() {
    let is = |name, value: &str| env::var(name).is_ok_and(|found| found == value);
    assert!(
        is("GITHUB_ACTIONS", "true") && is("BRUME_REAL_KEYS", "1"),
        "this test takes the real keyboard: it is only for the machines of GitHub"
    );
}

/// The window of Brume is the one that a real keyboard writes in.
pub fn is_brume_in_front() -> bool {
    name_in_front() == "BrumeWindow"
}

/// The kind of the window that a real keyboard writes in.
pub fn name_in_front() -> String {
    let mut name = [0; 64];
    // SAFETY: plain queries, with a buffer that outlives them.
    let length = unsafe { GetClassNameW(GetForegroundWindow(), &mut name) };
    String::from_utf16_lossy(&name[..length as usize])
}

/// Types all of it at once: nothing else comes in between. Gives how many strokes Windows has accepted.
pub fn strike(strokes: &[Stroke]) -> usize {
    check_the_machine();
    let input = |stroke: &Stroke| {
        let (key, flags) = match stroke {
            Stroke::Down(key) => (*key, KEYBD_EVENT_FLAGS(0)),
            Stroke::Up(key) => (*key, KEYEVENTF_KEYUP),
        };
        // SAFETY: plain query.
        let place = unsafe { MapVirtualKeyW(key.0.into(), MAPVK_VK_TO_VSC) };
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    wScan: place as u16,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        }
    };
    let inputs: Vec<_> = strokes.iter().map(input).collect();
    // SAFETY: the inputs outlive the call, which has their size.
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) as usize }
}

/// Opens a window that passes for the one of Brume, types in it, and reads nothing before `delay`. Gives the characters that
/// Windows made of these keys.
pub fn type_in_a_window(strokes: &[Stroke], delay: Duration) -> String {
    extern "system" fn answer(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        // SAFETY: forwards the arguments of the message.
        unsafe { DefWindowProcW(window, message, w, l) }
    }
    let class = WNDCLASSW {
        lpfnWndProc: Some(answer),
        lpszClassName: w!("BrumeWindow"),
        ..Default::default()
    };
    // SAFETY: plain calls with constant names; the window is closed before the end.
    let window = unsafe {
        RegisterClassW(&raw const class);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class.lpszClassName,
            w!("keys"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            50,
            50,
            400,
            300,
            None,
            None,
            None,
            None,
        )
    }
    .expect("a window can be opened");
    let mut text = String::new();
    let mut read = |time: Duration| {
        let start = Instant::now();
        while start.elapsed() < time {
            let mut message = MSG::default();
            // SAFETY: the messages of this thread.
            while unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                if message.message == WM_CHAR {
                    text.extend(char::from_u32(message.wParam.0 as u32));
                }
                // SAFETY: see above.
                unsafe {
                    let _ = TranslateMessage(&raw const message);
                    DispatchMessageW(&raw const message);
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
    };
    read(Duration::from_secs(1));
    let is_in_front = is_brume_in_front();
    let accepted = strike(strokes);
    thread::sleep(delay);
    read(Duration::from_secs(1));
    // SAFETY: the window of this thread.
    let _ = unsafe { DestroyWindow(window) };
    assert!(is_in_front, "the new window is in front of the others");
    assert_eq!(accepted, strokes.len(), "Windows takes every key");
    text
}
