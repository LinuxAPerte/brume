//! Pictures of the windows of the installer. Its own tests use this file too.
#![allow(unsafe_code)]

use std::{ffi::c_void, fs::File, path::Path, ptr, slice};

use windows::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, GdiFlush, SelectObject,
    },
    Storage::Xps::{PW_CLIENTONLY, PrintWindow},
};

/// Writes what is inside a window of this desktop in a PNG file. `size` is the one of its inside.
pub fn capture(window: HWND, (width, height): (i32, i32), file: &Path) {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels: *mut c_void = ptr::null_mut();
    // SAFETY: the description outlives the call. The picture has four bytes for each pixel, and is copied before the end
    // of its objects.
    let colours: Vec<u8> = unsafe {
        let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut pixels, None, 0).unwrap();
        let dc = CreateCompatibleDC(None);
        let before = SelectObject(dc, bitmap.into());
        assert!(PrintWindow(window, dc, PW_CLIENTONLY).as_bool());
        let _ = GdiFlush();
        let count = (width * height) as usize;
        let colours = slice::from_raw_parts(pixels.cast::<[u8; 4]>(), count)
            .iter()
            .flat_map(|pixel| [pixel[2], pixel[1], pixel[0]])
            .collect();
        SelectObject(dc, before);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
        colours
    };
    let file = File::create(file).unwrap();
    let mut file = png::Encoder::new(file, width as u32, height as u32);
    file.set_color(png::ColorType::Rgb);
    let mut file = file.write_header().unwrap();
    file.write_image_data(&colours).unwrap();
}
