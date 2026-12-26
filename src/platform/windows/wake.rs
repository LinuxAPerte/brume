//! Wakes the main thread when something was added to one of its queues.

use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

pub const WM_WAKE: u32 = WM_APP + 1;

/// Can be moved to a worker thread.
#[derive(Clone, Copy)]
pub struct Waker(isize);

impl Waker {
    pub fn new(window: HWND) -> Self {
        Self(window.0 as isize)
    }

    /// The window that the main thread listens to.
    pub fn window(self) -> HWND {
        HWND(self.0 as _)
    }

    pub fn wake(self) {
        // SAFETY: posting to a window that no longer exists only returns an error, and there is
        // nobody left to wake in that case.
        let _ = unsafe { PostMessageW(Some(self.window()), WM_WAKE, WPARAM(0), LPARAM(0)) };
    }
}
