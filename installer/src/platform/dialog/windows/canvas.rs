//! A picture in memory, where the drawings keep whole pixels, and which goes to the screen at once.

use std::{ffi::c_void, ptr, slice};

use windows::{
    Win32::{
        Foundation::RECT,
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
            DIB_RGB_COLORS, DRAW_TEXT_FORMAT, DT_CALCRECT, DT_CENTER, DT_EDITCONTROL, DT_NOPREFIX,
            DT_WORDBREAK, DeleteDC, DeleteObject, DrawTextW, GdiFlush, HBITMAP, HDC, HFONT,
            HGDIOBJ, SRCCOPY, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
        },
    },
    core::{Error, Result},
};

use super::{colors::Color, look::to_windows, page::Area};

pub const WRAPPED: DRAW_TEXT_FORMAT =
    DRAW_TEXT_FORMAT(DT_WORDBREAK.0 | DT_EDITCONTROL.0 | DT_NOPREFIX.0);
pub const CENTERED: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(DT_CENTER.0 | DT_NOPREFIX.0);

pub struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    pixels: *mut u32,
    width: i32,
    height: i32,
}

impl Canvas {
    pub fn new(target: HDC, width: i32, height: i32) -> Result<Self> {
        let info = BITMAPINFO {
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
        };
        let mut pixels: *mut c_void = ptr::null_mut();
        // SAFETY: the description outlives the call. `drop` releases both objects.
        unsafe {
            let bitmap =
                CreateDIBSection(Some(target), &info, DIB_RGB_COLORS, &mut pixels, None, 0)?;
            let dc = CreateCompatibleDC(Some(target));
            if dc.is_invalid() {
                let _ = DeleteObject(bitmap.into());
                return Err(Error::from_thread());
            }
            SetBkMode(dc, TRANSPARENT);
            Ok(Self {
                previous: SelectObject(dc, bitmap.into()),
                dc,
                bitmap,
                pixels: pixels.cast(),
                width,
                height,
            })
        }
    }

    pub fn size(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: the bitmap has this size and four bytes for each pixel. It lives as long as the canvas,
        // which is borrowed. `text` waits for Windows to finish its own drawing.
        unsafe { slice::from_raw_parts_mut(self.pixels, (self.width * self.height) as usize) }
    }

    /// Gives the height that the text takes, unless it is centred.
    pub fn text(
        &mut self,
        font: HFONT,
        color: Color,
        area: Area,
        text: &str,
        how: DRAW_TEXT_FORMAT,
    ) -> i32 {
        // SAFETY: the font belongs to a look that outlives the canvas.
        unsafe {
            SelectObject(self.dc, font.into());
            SetTextColor(self.dc, to_windows(color));
        }
        let height = draw_text(self.dc, text, area, how);
        // SAFETY: plain call.
        let _ = unsafe { GdiFlush() };
        height
    }

    /// Shows this part of the picture, at the same place.
    pub fn show(&self, target: HDC, part: &RECT) {
        let (width, height) = (part.right - part.left, part.bottom - part.top);
        // SAFETY: plain call on live objects.
        unsafe {
            let (left, top) = (part.left, part.top);
            let _ = BitBlt(
                target,
                left,
                top,
                width,
                height,
                Some(self.dc),
                left,
                top,
                SRCCOPY,
            );
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: this canvas made them, and the bitmap is no longer used by the context.
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Draws a text with the font of the context. Gives the height that it takes.
fn draw_text(dc: HDC, text: &str, area: Area, how: DRAW_TEXT_FORMAT) -> i32 {
    let mut text: Vec<u16> = text.encode_utf16().collect();
    let mut place = RECT {
        left: area.x,
        top: area.y,
        right: area.x.saturating_add(area.width),
        bottom: area.y.saturating_add(area.height),
    };
    // SAFETY: the text and its place outlive the call, which does not change the length of the text.
    unsafe { DrawTextW(dc, &mut text, &mut place, how) }
}

/// Width and height of a text that is cut to stay in a width.
pub fn measure(dc: HDC, font: HFONT, text: &str, width: i32) -> (i32, i32) {
    // An empty vector has no memory, and Windows reads it all the same.
    if text.is_empty() {
        return (0, 0);
    }
    let mut text: Vec<u16> = text.encode_utf16().collect();
    let mut place = RECT {
        // GDI counts on 27 bits.
        right: width.min(1 << 20),
        ..Default::default()
    };
    // SAFETY: the text and its place outlive the call. The font is selected only during it.
    unsafe {
        let previous = SelectObject(dc, font.into());
        DrawTextW(dc, &mut text, &mut place, WRAPPED | DT_CALCRECT);
        SelectObject(dc, previous);
    }
    (place.right, place.bottom)
}
