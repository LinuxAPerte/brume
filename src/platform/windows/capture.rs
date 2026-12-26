//! What the other programs see in what they record of the screen. Windows decides it for each window that is not inside
//! another one: what floats above the page needs it as much as the window of Brume.
#![allow(unsafe_code)]

use std::cell::{Cell, RefCell};

use windows::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            GWL_STYLE, GetWindowLongPtrW, SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE,
            WDA_MONITOR, WDA_NONE, WS_CHILD,
        },
    },
    core::Result,
};

thread_local! {
    static IS_HIDDEN: Cell<bool> = const { Cell::new(false) };
    /// The windows that float above the one of Brume, or that can.
    static FLOATING: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
}

/// This window can float above the one of Brume until `forget`.
pub fn watch(hwnd: HWND) {
    FLOATING.with_borrow_mut(|all| all.push(hwnd));
    follow(hwnd);
}

pub fn forget(hwnd: HWND) {
    FLOATING.with_borrow_mut(|all| all.retain(|&other| other != hwnd));
}

/// This window is new, or has just left the one of Brume.
pub fn follow(hwnd: HWND) {
    if is_floating(hwnd) {
        // `set` already did the same with the others. The veil can have been lifted while this one was inside.
        let _ = apply(hwnd, IS_HIDDEN.get());
    }
}

/// Shows the window and all that floats above it to the other programs, or hides them. All of them follow, or none.
pub fn set(window: HWND, is_captured: bool) -> Result<()> {
    let is_hidden = !is_captured;
    let mut all = vec![window];
    all.extend(FLOATING.with_borrow(Clone::clone));
    all.retain(|&hwnd| hwnd == window || is_floating(hwnd));
    let result = all.iter().try_for_each(|&hwnd| apply(hwnd, is_hidden));
    if result.is_err() {
        for &hwnd in &all {
            let _ = apply(hwnd, !is_hidden);
        }
    } else {
        IS_HIDDEN.set(is_hidden);
    }
    result
}

/// What is inside a window is seen or hidden with it.
fn is_floating(hwnd: HWND) -> bool {
    // SAFETY: plain query on a window of this process.
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) };
    style as u32 & WS_CHILD.0 == 0
}

/// Before Windows 10 version 2004, the other programs see a black window instead of nothing.
fn apply(hwnd: HWND, is_hidden: bool) -> Result<()> {
    // SAFETY: plain calls on a window of this process.
    unsafe {
        if !is_hidden {
            return SetWindowDisplayAffinity(hwnd, WDA_NONE);
        }
        SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)
            .or_else(|_| SetWindowDisplayAffinity(hwnd, WDA_MONITOR))
    }
}
