//! Finds the dialogs by the text of their buttons, and presses them.
#![allow(unsafe_code)]

use std::{env, path::Path, thread, time::Duration};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{IsWindowEnabled, VIRTUAL_KEY, VK_SPACE},
            WindowsAndMessaging::{
                BM_CLICK, BM_GETCHECK, BM_GETSTATE, BS_AUTOCHECKBOX, BS_TYPEMASK, BST_FOCUS,
                EnumChildWindows, FindWindowExW, GWL_STYLE, GetClassNameW, GetClientRect,
                GetParent, GetWindowLongPtrW, GetWindowTextW, IsWindowVisible, PostMessageW,
                SC_MINIMIZE, SC_RESTORE, SendMessageW, WM_CLOSE, WM_KEYDOWN, WM_KEYUP,
                WM_SYSCOMMAND,
            },
        },
    },
    core::{BOOL, w},
};

use super::{Computer, capture::capture, wait_until};

impl Computer {
    /// Waits for a dialog with this button or this choice, then presses it.
    #[track_caller]
    pub fn press(&self, text: &str) {
        self.wait_for(text);
        self.desktop.run(|| {
            let button = find(text).expect("the button is still there");
            // SAFETY: plain call. A window that is gone only gives an error.
            unsafe { PostMessageW(Some(button), BM_CLICK, WPARAM(0), LPARAM(0)) }
                .expect("the button is still there");
        });
    }

    /// Presses a key in the dialog that has this button.
    #[track_caller]
    pub fn press_key(&self, button: &str, key: VIRTUAL_KEY) {
        self.send_key(button, key, 1);
    }

    /// Presses and releases the space bar, which ticks a box.
    #[track_caller]
    pub fn press_space(&self, control: &str) {
        self.send_key(control, VK_SPACE, 1);
        self.desktop.run(|| {
            let control = find(control).expect("the box is still there");
            let (key, details) = (WPARAM(VK_SPACE.0.into()), LPARAM(3 << 30 | 1));
            // SAFETY: plain call.
            unsafe { PostMessageW(Some(control), WM_KEYUP, key, details) }
                .expect("the box is still there");
        });
    }

    /// Says that a key is still down.
    #[track_caller]
    pub fn hold_key(&self, button: &str, key: VIRTUAL_KEY) {
        self.send_key(button, key, 1 << 30 | 1);
    }

    #[track_caller]
    fn send_key(&self, button: &str, key: VIRTUAL_KEY, details: isize) {
        self.wait_for(button);
        self.desktop.run(|| {
            let button = find(button).expect("the button is still there");
            let key = WPARAM(key.0.into());
            // SAFETY: plain call.
            unsafe { PostMessageW(Some(button), WM_KEYDOWN, key, LPARAM(details)) }
                .expect("the button is still there");
        });
    }

    /// Waits for this button or this choice to have the keyboard.
    #[track_caller]
    pub fn wait_for_focus(&self, text: &str) {
        let has_focus = |control: HWND| {
            // SAFETY: plain query.
            unsafe { SendMessageW(control, BM_GETSTATE, None, None).0 as u32 & BST_FOCUS != 0 }
        };
        wait_until(text, || {
            self.desktop.run(|| find(text).is_some_and(has_focus))
        });
    }

    /// Reduces the dialog that has this button, then brings it back.
    #[track_caller]
    pub fn reduce_and_restore(&self, button: &str) {
        self.wait_for(button);
        self.desktop.run(|| {
            let button = find(button).expect("the button is still there");
            for command in [SC_MINIMIZE, SC_RESTORE] {
                let command = Some(WPARAM(command as usize));
                // SAFETY: plain calls.
                unsafe {
                    let dialog = GetParent(button).expect("the dialog is still there");
                    SendMessageW(dialog, WM_SYSCOMMAND, command, None);
                }
            }
        });
    }

    /// Uses the cross of the dialog that has this button.
    #[track_caller]
    pub fn use_cross(&self, button: &str) {
        self.wait_for(button);
        self.desktop.run(|| {
            let button = find(button).expect("the button is still there");
            // SAFETY: plain calls.
            unsafe { PostMessageW(GetParent(button).ok(), WM_CLOSE, WPARAM(0), LPARAM(0)) }
                .expect("the dialog is still there");
        });
    }

    /// Waits for a dialog with this button or this choice, that can be used.
    #[track_caller]
    pub fn wait_for(&self, text: &str) {
        wait_until(text, || self.desktop.run(|| find(text).is_some()));
    }

    /// Empties the box of the dialog that has this button.
    #[track_caller]
    pub fn empty_box(&self, button: &str) {
        self.wait_for(button);
        self.desktop.run(|| {
            let mut controls = usable().into_iter().map(|(control, _)| control);
            let check_box = controls.find(|&control| is_box(control));
            let check_box = check_box.expect("the dialog has a box");
            // SAFETY: plain calls.
            unsafe {
                SendMessageW(check_box, BM_CLICK, None, None);
                assert_eq!(SendMessageW(check_box, BM_GETCHECK, None, None).0, 0);
            }
        });
    }

    /// Whether this choice is ticked.
    pub fn is_ticked(&self, text: &str) -> bool {
        self.desktop.run(|| {
            let button = find(text).expect("the choice is there");
            // SAFETY: plain query.
            unsafe { SendMessageW(button, BM_GETCHECK, None, None).0 == 1 }
        })
    }

    /// Waits for the window of the real Brume.
    #[track_caller]
    pub fn wait_for_brume(&self) {
        wait_until("the window of Brume", || {
            self.desktop.run(|| brume().is_some())
        });
    }

    /// Uses the cross of the real Brume.
    pub fn close_brume(&self) {
        self.desktop.run(|| {
            // SAFETY: plain call.
            unsafe { PostMessageW(brume(), WM_CLOSE, WPARAM(0), LPARAM(0)) }
                .expect("Brume is still there");
        });
    }

    /// Writes a picture of the open dialog in the folder `BRUME_PICTURES`, if there is one.
    pub fn picture(&self, name: &str) {
        let Some(folder) = env::var_os("BRUME_PICTURES") else {
            return;
        };
        // The page appears little by little.
        thread::sleep(Duration::from_millis(1500));
        self.desktop.run(|| {
            let mut size = RECT::default();
            // SAFETY: the rectangle outlives the call.
            let dialog = unsafe {
                let dialog = FindWindowExW(None, None, w!("BrumeSetup"), None).unwrap();
                GetClientRect(dialog, &mut size).unwrap();
                dialog
            };
            let path = Path::new(&folder).join(name).with_extension("png");
            capture(dialog, (size.right, size.bottom), &path);
        });
    }

    /// The texts of everything that can be pressed, in every open dialog.
    pub fn buttons(&self) -> Vec<String> {
        let mut texts: Vec<_> = self
            .desktop
            .run(|| usable().into_iter().map(|(_, text)| text).collect());
        texts.sort();
        texts
    }
}

fn brume() -> Option<HWND> {
    // SAFETY: plain queries.
    unsafe {
        let window = FindWindowExW(None, None, w!("BrumeWindow"), None).ok()?;
        IsWindowVisible(window).as_bool().then_some(window)
    }
}

fn find(text: &str) -> Option<HWND> {
    usable()
        .into_iter()
        .find_map(|(button, name)| (name == text).then_some(button))
}

/// The buttons, choices and boxes of the dialogs of the current desktop, with their texts.
fn usable() -> Vec<(HWND, String)> {
    let mut windows: Vec<HWND> = Vec::new();
    let mut dialog = None;
    // SAFETY: plain queries. A window that disappears meanwhile only gives an error. The list outlives
    // the calls that fill it.
    unsafe {
        while let Ok(next) = FindWindowExW(None, dialog, w!("BrumeSetup"), None) {
            let list = LPARAM(&raw mut windows as isize);
            let _ = EnumChildWindows(Some(next), Some(add), list);
            dialog = Some(next);
        }
        windows
            .into_iter()
            .filter(|&window| {
                let mut class = [0; 16];
                let length = GetClassNameW(window, &mut class) as usize;
                String::from_utf16_lossy(&class[..length]) == "Button"
                    && IsWindowVisible(window).as_bool()
                    && IsWindowEnabled(window).as_bool()
            })
            .map(|window| {
                let mut text = [0; 256];
                let length = GetWindowTextW(window, &mut text) as usize;
                (window, String::from_utf16_lossy(&text[..length]))
            })
            .filter(|(_, text)| !text.is_empty())
            .collect()
    }
}

fn is_box(control: HWND) -> bool {
    // SAFETY: plain query.
    let style = unsafe { GetWindowLongPtrW(control, GWL_STYLE) } as i32;
    style & BS_TYPEMASK == BS_AUTOCHECKBOX
}

/// `list` points to the vector of `usable`.
unsafe extern "system" fn add(window: HWND, list: LPARAM) -> BOOL {
    // SAFETY: `usable` waits for the end of the enumeration, and nothing else uses the vector.
    unsafe { (*(list.0 as *mut Vec<HWND>)).push(window) };
    true.into()
}
