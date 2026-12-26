//! Child windows, one for each web view.

use windows::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{
        CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, RGN_OR, SetWindowRgn,
    },
    UI::{
        Input::KeyboardAndMouse::{EnableWindow, GetFocus, IsWindowEnabled},
        WindowsAndMessaging::*,
    },
};

use crate::engine::view::Corners;

/// Child window holding one web view. Destroyed when dropped.
pub struct ViewHost(pub(super) HWND);

impl ViewHost {
    pub fn hwnd(&self) -> HWND {
        self.0
    }

    pub fn set_bounds(&self, x: i32, y: i32, width: i32, height: i32) {
        // SAFETY: plain call on our own window.
        let _ = unsafe {
            SetWindowPos(
                self.0,
                None,
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
    }

    pub fn cut_corners(&self, width: i32, height: i32, corners: Corners) {
        // SAFETY: the region belongs to the window once it is given, and the other one is deleted.
        unsafe {
            let shape = match corners {
                Corners::Whole => None,
                Corners::Round(size) => {
                    let round = 2 * size;
                    Some(CreateRoundRectRgn(
                        0,
                        0,
                        width + 1,
                        height + 1,
                        round,
                        round,
                    ))
                }
                Corners::Notched(size) => {
                    let shape = CreateRectRgn(size, 0, width - size, height);
                    let sides = CreateRectRgn(0, size, width, height - size);
                    CombineRgn(Some(shape), Some(shape), Some(sides), RGN_OR);
                    let _ = DeleteObject(sides.into());
                    Some(shape)
                }
            };
            SetWindowRgn(self.0, shape, true);
        }
    }

    pub fn set_visible(&self, visible: bool) {
        let command = if visible { SW_SHOWNA } else { SW_HIDE };
        // SAFETY: plain call on our own window.
        let _ = unsafe { ShowWindow(self.0, command) };
    }

    /// The mouse goes through a disabled window.
    pub fn set_enabled(&self, enabled: bool) {
        // SAFETY: plain call on our own window.
        let _ = unsafe { EnableWindow(self.0, enabled) };
    }

    pub fn is_enabled(&self) -> bool {
        // SAFETY: plain query.
        unsafe { IsWindowEnabled(self.0) }.as_bool()
    }

    /// The view receives what is typed. The window that does belongs to the engine, and is inside the one
    /// that the engine has in this process.
    pub fn has_keyboard(&self) -> bool {
        // SAFETY: plain queries.
        unsafe {
            let focused = GetFocus();
            IsChild(self.0, focused).as_bool()
                && GetParent(focused).is_ok_and(|parent| parent != self.0)
        }
    }

    /// The window that the engine has in this process, once the view is there.
    pub fn door(&self) -> Option<HWND> {
        // SAFETY: plain query on our own window.
        unsafe { GetWindow(self.0, GW_CHILD) }.ok()
    }

    /// The window that the engine has in this process received the keyboard, and has not given it to the other one yet.
    pub fn is_between(&self) -> bool {
        // SAFETY: plain queries.
        unsafe {
            let focused = GetFocus();
            !focused.is_invalid() && GetParent(focused).is_ok_and(|parent| parent == self.0)
        }
    }

    pub fn raise(&self) {
        // SAFETY: plain call on our own window.
        let _ = unsafe {
            SetWindowPos(
                self.0,
                Some(HWND_TOP),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        };
    }
}

impl Drop for ViewHost {
    fn drop(&mut self) {
        // SAFETY: the window was created by `create_view_host` on this thread.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}
