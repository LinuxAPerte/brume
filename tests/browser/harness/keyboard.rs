//! Sends keys to the window of one browser, without touching the keyboard of the user.
#![allow(unsafe_code)]

use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
    thread,
    time::Duration,
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT, WPARAM},
        System::Threading::{AttachThreadInput, GetCurrentThreadId},
        UI::{
            Input::KeyboardAndMouse::{
                GetKeyboardLayout, GetKeyboardState, MAPVK_VK_TO_VSC, MapVirtualKeyExW,
                SetKeyboardState, VIRTUAL_KEY, VK_CONTROL, VK_LEFT, VK_MENU, VK_RIGHT, VK_SHIFT,
                VkKeyScanExW,
            },
            WindowsAndMessaging::{
                FindWindowExW, GA_PARENT, GUITHREADINFO, GetAncestor, GetClassNameW, GetClientRect,
                GetGUIThreadInfo, GetWindowThreadProcessId, PostMessageW, WM_KEYDOWN, WM_KEYUP,
                WM_SYSKEYDOWN, WM_SYSKEYUP,
            },
        },
    },
    core::w,
};

use super::{process::Desktop, wait_for};

const PRESSED: u8 = 0x80;
/// Flags of the key messages: extended key, Alt held, key that stays down, and key going up.
const EXTENDED: isize = 1 << 24;
const WITH_ALT: isize = 1 << 29;
const REPEATED: isize = 1 << 30;
const GOING_UP: isize = 0b11 << 30;
/// How Windows repeats a key that stays down, with its shortest delay.
const REPEAT_DELAY: Duration = Duration::from_millis(250);
const REPEAT_INTERVAL: Duration = Duration::from_millis(33);

/// Holds a key and its modifiers until `released` is closed, and says in `pressed` who has the key. Must run on the desktop of
/// the browser, where its window is alone.
pub fn hold(
    modifiers: &[VIRTUAL_KEY],
    key: VIRTUAL_KEY,
    is_repeated: bool,
    pressed: Sender<String>,
    released: Receiver<()>,
) {
    let window = wait_for("a view has the keyboard", focused_window);
    let place = place_of(window);
    let has_alt = modifiers.contains(&VK_MENU);
    let (down, up) = if has_alt {
        (WM_SYSKEYDOWN, WM_SYSKEYUP)
    } else {
        (WM_KEYDOWN, WM_KEYUP)
    };
    // SAFETY: plain calls. Attaching gives access to the key state that the window reads. It is not
    // the one of the real keyboard, and it is put back before leaving.
    unsafe {
        let thread = GetWindowThreadProcessId(window, None);
        let own = GetCurrentThreadId();
        AttachThreadInput(own, thread, true).expect("the threads can share their key state");
        let mut before = [0; 256];
        GetKeyboardState(&mut before).expect("the key state can be read");
        let mut state = before;
        for modifier in [VK_CONTROL, VK_SHIFT, VK_MENU] {
            let is_held = modifiers.contains(&modifier);
            state[modifier.0 as usize] = if is_held { PRESSED } else { 0 };
        }
        SetKeyboardState(&state).expect("the key state can be changed");
        let layout = Some(GetKeyboardLayout(thread));
        let place_of_key = MapVirtualKeyExW(key.0.into(), MAPVK_VK_TO_VSC, layout);
        let mut details = 1 | (place_of_key as isize) << 16;
        if [VK_LEFT, VK_RIGHT].contains(&key) {
            details |= EXTENDED;
        }
        if has_alt {
            details |= WITH_ALT;
        }
        let post = |message, details| {
            let key = WPARAM(key.0.into());
            PostMessageW(Some(window), message, key, LPARAM(details)).expect("the window is open");
        };
        post(down, details);
        let _ = pressed.send(place);
        drop(pressed);
        let mut wait = REPEAT_DELAY;
        while released.recv_timeout(wait) == Err(RecvTimeoutError::Timeout) {
            wait = REPEAT_INTERVAL;
            // The first key can give the keyboard to another view.
            if let (true, Some(window)) = (is_repeated, focused_window()) {
                let key = WPARAM(key.0.into());
                let _ = PostMessageW(Some(window), down, key, LPARAM(details | REPEATED));
            }
        }
        // The window may be gone, with the tab that the key closed.
        let key = WPARAM(key.0.into());
        let _ = PostMessageW(Some(window), up, key, LPARAM(details | GOING_UP));
        let _ = SetKeyboardState(&before);
        let _ = AttachThreadInput(own, thread, false);
    }
}

/// The key that gives this sign on the keyboard of the browser, and whether it needs Shift: a digit does on a French one.
pub fn key_of(sign: char) -> (VIRTUAL_KEY, bool) {
    let window = wait_for("a view has the keyboard", focused_window);
    // SAFETY: plain queries.
    let [key, shift] = unsafe {
        let layout = GetKeyboardLayout(GetWindowThreadProcessId(window, None));
        VkKeyScanExW(sign as u16, layout).to_le_bytes()
    };
    // Ctrl and Alt, that some signs need, are shortcuts for the browser. No key at all gives 255.
    assert!(shift <= 1, "no simple key for {sign}");
    (VIRTUAL_KEY(key.into()), shift == 1)
}

/// Types a letter as fast as it can until `end` is closed, and returns how many times.
pub fn type_without_end(letter: VIRTUAL_KEY, end: Receiver<()>) -> usize {
    let mut count = 0;
    while end.try_recv() == Err(TryRecvError::Empty) {
        if let Some(window) = focused_window() {
            let key = WPARAM(letter.0.into());
            // SAFETY: plain calls.
            unsafe {
                PostMessageW(Some(window), WM_KEYDOWN, key, LPARAM(1)).expect("the window is open");
                let _ = PostMessageW(Some(window), WM_KEYUP, key, LPARAM(1 | GOING_UP));
            }
            count += 1;
        }
        thread::sleep(Duration::from_millis(1));
    }
    count
}

/// Presses a key until `wait` returns on a desktop where the browser is still opening, and says who had it.
pub fn tap(
    desktop: &Desktop,
    modifiers: &[VIRTUAL_KEY],
    key: VIRTUAL_KEY,
    wait: impl FnOnce(),
) -> String {
    let (release, released) = mpsc::channel();
    let (press, pressed) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(move || desktop.run(move || hold(modifiers, key, false, press, released)));
        let place = pressed.recv().expect("a window has the key");
        wait();
        drop(release);
        place
    })
}

/// The view that a window belongs to, and whether it is the one that the engine has in the process of Brume, which cannot
/// read what is typed. The interface fills the window, and a page only a part of it.
fn place_of(window: HWND) -> String {
    let area = |window| {
        let mut area = RECT::default();
        // SAFETY: plain query; a window that is gone leaves the area empty.
        let _ = unsafe { GetClientRect(window, &mut area) };
        (area.right, area.bottom)
    };
    let class = |window| {
        let mut name = [0; 64];
        // SAFETY: plain query, with a buffer that outlives it.
        let length = unsafe { GetClassNameW(window, &mut name) };
        String::from_utf16_lossy(&name[..length as usize])
    };
    let (mut one, mut depth) = (window, 0);
    loop {
        // SAFETY: plain query.
        let parent = unsafe { GetAncestor(one, GA_PARENT) };
        if class(one) == "BrumeView" {
            let owner = if area(one) == area(parent) {
                "interface"
            } else {
                "page"
            };
            return match depth {
                0 | 1 => format!("{owner}, not yet"),
                _ => owner.to_owned(),
            };
        }
        if parent.is_invalid() || class(one) == "BrumeWindow" {
            return class(window);
        }
        (one, depth) = (parent, depth + 1);
    }
}

/// Window that receives the keys typed in the browser.
fn focused_window() -> Option<HWND> {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: plain queries; a window that disappears meanwhile only gives an error.
    unsafe {
        let browser = FindWindowExW(None, None, w!("BrumeWindow"), None).ok()?;
        GetGUIThreadInfo(GetWindowThreadProcessId(browser, None), &mut info).ok()?;
    }
    (!info.hwndFocus.is_invalid()).then_some(info.hwndFocus)
}
