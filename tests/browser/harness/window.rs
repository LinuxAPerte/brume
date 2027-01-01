//! What appears on the desktop of the browser: its window, or the system message that replaces it.
#![allow(unsafe_code)]

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{
            FindWindowExW, GetDlgItem, GetWindowTextW, IsWindowVisible, PostMessageW, SC_CLOSE,
            SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetWindowPos, WM_CLOSE, WM_GETTEXT,
            WM_SYSCOMMAND,
        },
    },
    core::PCWSTR,
};

use super::{
    process::{Desktop, wide},
    wait_for,
};

/// Class of the window of the browser, defined in `src/platform/window`.
const BROWSER: &str = "BrumeWindow";
/// Class of the message boxes of Windows, and identifier of their text.
const MESSAGE: &str = "#32770";
const TEXT: i32 = 0xffff;

pub struct Window<'a> {
    desktop: &'a Desktop,
    handle: usize,
}

impl<'a> Window<'a> {
    #[track_caller]
    pub fn of_the_browser(desktop: &'a Desktop) -> Self {
        Self::wait(desktop, "the window appears", BROWSER)
    }

    #[track_caller]
    pub fn of_a_message(desktop: &'a Desktop) -> Self {
        Self::wait(desktop, "a message appears", MESSAGE)
    }

    pub fn wait(desktop: &'a Desktop, what: &str, class: &str) -> Self {
        let class = wide(class);
        let find = || {
            // SAFETY: plain queries with a zero-terminated name.
            unsafe {
                let window = FindWindowExW(None, None, PCWSTR(class.as_ptr()), None).ok()?;
                IsWindowVisible(window)
                    .as_bool()
                    .then_some(window.0 as usize)
            }
        };
        let handle = desktop.run(|| wait_for(what, find));
        Self { desktop, handle }
    }

    /// Text of a message.
    pub fn text(&self) -> String {
        let window = self.handle;
        self.desktop.run(move || {
            let mut text = [0u16; 2048];
            let size = WPARAM(text.len());
            let buffer = LPARAM(text.as_mut_ptr() as isize);
            // SAFETY: Windows copies at most the length given with the buffer, before returning.
            let length = unsafe {
                let label = GetDlgItem(Some(HWND(window as _)), TEXT).expect("a message is open");
                SendMessageW(label, WM_GETTEXT, Some(size), Some(buffer))
            };
            String::from_utf16_lossy(&text[..length.0 as usize])
        })
    }

    pub fn title(&self) -> String {
        let window = self.handle;
        self.desktop.run(move || {
            let mut title = [0u16; 512];
            // SAFETY: Windows copies at most the length of the buffer.
            let length = unsafe { GetWindowTextW(HWND(window as _), &mut title) };
            String::from_utf16_lossy(&title[..length as usize])
        })
    }

    pub fn resize(&self, width: i32, height: i32) {
        let window = self.handle;
        self.desktop.run(move || {
            let flags = SWP_NOACTIVATE | SWP_NOZORDER;
            // SAFETY: plain call; a window that disappeared meanwhile only gives an error.
            unsafe { SetWindowPos(HWND(window as _), None, 0, 0, width, height, flags) }
                .expect("the window is open");
        });
    }

    /// Asks the window to close, like its button does.
    pub fn close(self) {
        let window = self.handle;
        self.desktop.run(move || {
            // SAFETY: plain call; a window that disappeared meanwhile only gives an error.
            unsafe { PostMessageW(Some(HWND(window as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) }
                .expect("the window is open");
        });
    }

    /// The command that Windows sends for its own cross, and the engine for an extension.
    pub fn close_like_the_system(self) {
        let window = self.handle;
        self.desktop.run(move || {
            let command = WPARAM(SC_CLOSE as usize);
            // SAFETY: see `close`.
            unsafe { PostMessageW(Some(HWND(window as _)), WM_SYSCOMMAND, command, LPARAM(0)) }
                .expect("the window is open");
        });
    }
}
