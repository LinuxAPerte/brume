//! What floats above the page: a window of its own, as transparent as what is drawn on it.

use brume_native::Rect;
use windows::Win32::{
    Foundation::{COLORREF, HWND, POINT, RECT, SIZE},
    Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
        CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject,
    },
    UI::WindowsAndMessaging::*,
};

use crate::platform::surface::Client;

/// Whether the mouse stops on the panel, or goes to what is under it, also when that belongs to another process.
pub fn set_reachable(hwnd: HWND, is_reachable: bool) {
    // SAFETY: plain calls on our own window. Its styles are bits.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let through = WS_EX_TRANSPARENT.0 as isize;
        let wanted = if is_reachable {
            style & !through
        } else {
            style | through
        };
        if wanted != style {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted);
        }
    }
}

/// A click on a panel is a click on its window. Behind another program, what gives something to a page would refuse all the
/// clicks: see `guard` in `brume_native`.
pub fn bring_owner_to_front(hwnd: HWND) {
    // SAFETY: plain calls on our own windows, during a click of the user, who chooses what is in front.
    unsafe {
        let front = GetForegroundWindow();
        // The field of a question floats too, and keeps the keyboard.
        let is_ours = |owner| front == owner || GetWindow(front, GW_OWNER) == Ok(owner);
        if let Ok(owner) = GetWindow(hwnd, GW_OWNER)
            && !is_ours(owner)
        {
            let _ = SetForegroundWindow(owner);
        }
    }
}

/// Gives a whole panel to Windows, with its transparency.
pub fn draw(hwnd: HWND, client: &dyn Client) {
    let mut size = RECT::default();
    // SAFETY: plain query on our own window.
    let _ = unsafe { GetClientRect(hwnd, &raw mut size) };
    let (width, height) = (size.right, size.bottom);
    if width <= 0 || height <= 0 {
        return;
    }
    // SAFETY: the picture holds `width` by `height` pixels of four bytes, and only this function uses it, until it is
    // deleted. Windows makes its own copy.
    unsafe {
        let mut bits = std::ptr::null_mut();
        let info = format(width, height);
        let Ok(picture) = CreateDIBSection(
            None,
            &raw const info,
            DIB_RGB_COLORS,
            &raw mut bits,
            None,
            0,
        ) else {
            return;
        };
        let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), (width * height) as usize);
        client.draw(Rect::new(0, 0, width, height), pixels);
        let paper = CreateCompatibleDC(None);
        let former = SelectObject(paper, picture.into());
        let _ = UpdateLayeredWindow(
            hwnd,
            None,
            None,
            Some(&SIZE {
                cx: width,
                cy: height,
            }),
            Some(paper),
            Some(&POINT::default()),
            COLORREF(0),
            Some(&BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            }),
            ULW_ALPHA,
        );
        SelectObject(paper, former);
        let _ = DeleteDC(paper);
        let _ = DeleteObject(picture.into());
    }
}

/// Of pixels given line after line, from the top.
pub fn format(width: i32, height: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // The first line is the one at the top.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    }
}
