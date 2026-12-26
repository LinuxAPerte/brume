//! A still picture of the window, put over it while the engine cannot draw.

use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::Dwm::DwmFlush,
        Graphics::Gdi::{
            ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, CreatePatternBrush,
            DeleteDC, DeleteObject, GdiFlush, GetDC, HBITMAP, ReleaseDC, SelectObject,
            UpdateWindow,
        },
        Storage::Xps::{PRINT_WINDOW_FLAGS, PW_CLIENTONLY, PrintWindow},
        UI::WindowsAndMessaging::*,
    },
    core::{Error, PCWSTR, Result, w},
};

use super::Window;

/// Only the content, with what the graphics card made (`PW_RENDERFULLCONTENT`, missing from the crate).
const EVERYTHING_INSIDE: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(PW_CLIENTONLY.0 | 2);
const CLASS_NAME: PCWSTR = w!("BrumeCover");

/// Taken away when dropped.
pub struct Cover {
    hwnd: Option<HWND>,
    picture: HBITMAP,
}

impl Window {
    /// Covers the window with its own picture. The mouse and the keyboard go through it.
    pub fn cover(&self) -> Result<Cover> {
        let mut cover = Cover {
            hwnd: None,
            picture: self.picture()?,
        };
        let (width, height) = self.client_size();
        let mut corner = POINT::default();
        // SAFETY: plain calls on our own windows; the picture lives as long as the window that shows it.
        unsafe {
            let _ = ClientToScreen(self.hwnd, &mut corner);
            // The picture is the background of the window: nothing else can be seen, even for a moment.
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(cover_proc),
                hbrBackground: CreatePatternBrush(cover.picture),
                lpszClassName: CLASS_NAME,
                ..Default::default()
            });
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                CLASS_NAME,
                w!(""),
                WS_POPUP,
                corner.x,
                corner.y,
                width,
                height,
                Some(self.hwnd),
                None,
                None,
                None,
            )?;
            cover.hwnd = Some(hwnd);
            // It appears at once, when the picture is drawn.
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA)?;
            // The system leaves the windows of the program in front above it.
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOP),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW,
            );
            let _ = UpdateWindow(hwnd);
            let _ = GdiFlush();
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
            // Waits until it is on the screen.
            let _ = DwmFlush();
        }
        Ok(cover)
    }

    fn picture(&self) -> Result<HBITMAP> {
        let (width, height) = self.client_size();
        // SAFETY: every object made here is given back, except the picture when it is drawn.
        unsafe {
            let screen = GetDC(None);
            let copy = CreateCompatibleDC(Some(screen));
            let picture = CreateCompatibleBitmap(screen, width, height);
            let before = SelectObject(copy, picture.into());
            let is_drawn = PrintWindow(self.hwnd, copy, EVERYTHING_INSIDE).as_bool();
            SelectObject(copy, before);
            let _ = DeleteDC(copy);
            ReleaseDC(None, screen);
            if !is_drawn {
                let _ = DeleteObject(picture.into());
                return Err(Error::from_thread());
            }
            Ok(picture)
        }
    }
}

impl Drop for Cover {
    fn drop(&mut self) {
        // SAFETY: the window was created by `cover` on this thread. Its class gives the brush back.
        unsafe {
            if let Some(hwnd) = self.hwnd {
                let _ = DestroyWindow(hwnd);
            }
            let _ = UnregisterClassW(CLASS_NAME, None);
            let _ = DeleteObject(self.picture.into());
        }
    }
}

extern "system" fn cover_proc(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: the arguments are the ones given by the system.
    unsafe { DefWindowProcW(hwnd, message, w, l) }
}
