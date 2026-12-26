//! Looks at the window of one browser and clicks in it, without touching the screen or the mouse of
//! the user. Everything here must run on the desktop of the browser, where its window is alone.
#![allow(unsafe_code)]

use std::sync::atomic::{AtomicBool, Ordering};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            BITMAPINFO, BITMAPINFOHEADER, ClientToScreen, CreateCompatibleBitmap,
            CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, GetPixel,
            ReleaseDC, ScreenToClient, SelectObject,
        },
        Storage::Xps::{PRINT_WINDOW_FLAGS, PW_CLIENTONLY, PrintWindow},
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

const LEFT_BUTTON: usize = 1;
const RIGHT_BUTTON: usize = 2;
/// Draws the content made by the graphics card too. Missing from the `windows` crate.
const PW_RENDERFULLCONTENT: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(2);

/// A place in proportion of the size of the window.
type Place = (f64, f64);

/// Window of the browser, its size in real pixels, and the place inside it.
fn find((x, y): Place) -> (HWND, RECT, POINT) {
    let mut size = RECT::default();
    // SAFETY: plain calls; the setting only concerns this thread.
    let window = unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let window =
            FindWindowExW(None, None, w!("BrumeWindow"), None).expect("the window is open");
        GetClientRect(window, &mut size).expect("the window has a size");
        window
    };
    let point = POINT {
        x: (f64::from(size.right) * x) as i32,
        y: (f64::from(size.bottom) * y) as i32,
    };
    (window, size, point)
}

const CLICK: [(u32, usize); 3] = [
    (WM_MOUSEMOVE, 0),
    (WM_LBUTTONDOWN, LEFT_BUTTON),
    (WM_LBUTTONUP, 0),
];

const RIGHT_CLICK: [(u32, usize); 3] = [
    (WM_MOUSEMOVE, 0),
    (WM_RBUTTONDOWN, RIGHT_BUTTON),
    (WM_RBUTTONUP, 0),
];

/// Clicks on the view that the mouse of a user would reach.
pub fn click(place: Place) {
    let (window, _, point) = find(place);
    post(window, point, &CLICK);
}

/// The same at a place in pixels.
pub fn click_at((x, y): (i32, i32)) {
    let (window, ..) = find((0.0, 0.0));
    post(window, POINT { x, y }, &CLICK);
}

/// The mouse arrives at this place from the left, as a hand does.
pub fn reach((x, y): (i32, i32)) {
    let (window, ..) = find((0.0, 0.0));
    for left in [24, 12, 0] {
        post(window, POINT { x: x - left, y }, &CLICK[..1]);
    }
}

/// At a place in pixels.
pub fn right_click((x, y): (i32, i32)) {
    let (window, ..) = find((0.0, 0.0));
    post(window, POINT { x, y }, &RIGHT_CLICK);
}

fn post(window: HWND, mut point: POINT, messages: &[(u32, usize)]) {
    // SAFETY: plain calls; a message to a window that is gone only gives an error.
    unsafe {
        let _ = ClientToScreen(window, &mut point);
        let view = WindowFromPoint(point);
        let _ = ScreenToClient(view, &mut point);
        let position = LPARAM(((point.y << 16) | point.x) as isize);
        for &(message, buttons) in messages {
            PostMessageW(Some(view), message, WPARAM(buttons), position).expect("the view is open");
        }
    }
}

/// Tells whether the other programs can see the window on the screen.
pub fn is_captured() -> bool {
    let (window, ..) = find((0.0, 0.0));
    let mut affinity = 0;
    // SAFETY: the pointer is valid during the call.
    unsafe { GetWindowDisplayAffinity(window, &mut affinity) }.expect("the window is open");
    affinity == WDA_NONE.0
}

/// For each window that Brume shows above the page, whether the other programs can see it on the screen.
pub fn captured_above_the_page() -> Vec<bool> {
    let mut found = Vec::new();
    for class in [w!("BrumeSurface"), w!("BrumeField")] {
        let mut last = None;
        // SAFETY: plain queries; a window that disappears meanwhile only gives an error. The pointer is valid during the call.
        unsafe {
            while let Ok(window) = FindWindowExW(None, last, class, None) {
                let mut affinity = 0;
                if IsWindowVisible(window).as_bool()
                    && GetWindowDisplayAffinity(window, &mut affinity).is_ok()
                {
                    found.push(affinity == WDA_NONE.0);
                }
                last = Some(window);
            }
        }
    }
    found
}

/// Number of windows that the engine shows on the screen: lists, calendars and help texts.
pub fn windows_of_the_engine() -> usize {
    let mut count = 0;
    let mut last = None;
    // SAFETY: plain queries; a window that disappears meanwhile only gives an error.
    unsafe {
        while let Ok(window) = FindWindowExW(None, last, w!("Chrome_WidgetWin_1"), None) {
            count += usize::from(IsWindowVisible(window).as_bool());
            last = Some(window);
        }
    }
    count
}

/// Colour shown at a place of the window: red, green and blue.
pub fn color(place: Place) -> [u8; 3] {
    let (window, size, point) = find(place);
    color_in(window, size, point).expect("the window can be drawn")
}

/// The same in the picture that covers the window, when there is one.
pub fn cover_color(place: Place) -> Option<[u8; 3]> {
    let (_, size, point) = find(place);
    let mut alpha = 0;
    // SAFETY: plain calls, and the pointer is valid.
    let cover = unsafe {
        let cover = FindWindowExW(None, None, w!("BrumeCover"), None).ok()?;
        GetLayeredWindowAttributes(cover, None, Some(&mut alpha), None).ok()?;
        cover
    };
    if alpha == 0 {
        return None;
    }
    // It can go at any moment.
    color_in(cover, size, point)
}

/// The whole window, as a file of Windows for pictures.
pub fn picture() -> Vec<u8> {
    let (window, size, _) = find((0.0, 0.0));
    let (width, height) = (size.right, size.bottom);
    let header = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width,
        biHeight: height,
        biPlanes: 1,
        biBitCount: 32,
        ..Default::default()
    };
    let mut pixels = vec![0_u8; (width * height * 4) as usize];
    // SAFETY: the pixels have the size that the header gives, and every object made here is given back.
    unsafe {
        let screen = GetDC(None);
        let copy = CreateCompatibleDC(Some(screen));
        let image = CreateCompatibleBitmap(screen, width, height);
        let before = SelectObject(copy, image.into());
        let how = PRINT_WINDOW_FLAGS(PW_CLIENTONLY.0 | PW_RENDERFULLCONTENT.0);
        let is_drawn = PrintWindow(window, copy, how).as_bool();
        SelectObject(copy, before);
        let mut about = BITMAPINFO {
            bmiHeader: header,
            ..Default::default()
        };
        let lines = GetDIBits(
            copy,
            image,
            0,
            height as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut about,
            DIB_RGB_COLORS,
        );
        let _ = DeleteObject(image.into());
        let _ = DeleteDC(copy);
        ReleaseDC(None, screen);
        assert!(is_drawn && lines == height, "the window can be drawn");
    }
    let start = 14 + size_of::<BITMAPINFOHEADER>() as u32;
    let mut file = b"BM".to_vec();
    for number in [start + pixels.len() as u32, 0, start, header.biSize] {
        file.extend(number.to_le_bytes());
    }
    for number in [width, height] {
        file.extend(number.to_le_bytes());
    }
    // One plane, 32 bits for each pixel, and nothing else to say.
    file.extend([1, 0, 32, 0]);
    file.extend([0; 24]);
    file.extend(pixels);
    file
}

/// Puts the window of another program in front of the browser until `is_over`. Gives false if the picture
/// that covers the browser is ever above it.
pub fn stays_in_front(is_over: &AtomicBool) -> bool {
    let mut stays = true;
    // SAFETY: plain calls; the window is made and destroyed here.
    unsafe {
        let style = WS_POPUP | WS_VISIBLE;
        let other = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!(""),
            style,
            0,
            0,
            50,
            50,
            None,
            None,
            None,
            None,
        )
        .expect("a window can be made");
        while !is_over.load(Ordering::Relaxed) {
            let mut below = FindWindowExW(None, None, w!("BrumeCover"), None)
                .ok()
                .filter(|cover| IsWindowVisible(*cover).as_bool());
            while let Some(window) = below {
                stays &= window != other;
                below = GetWindow(window, GW_HWNDNEXT).ok();
            }
        }
        let _ = DestroyWindow(other);
    }
    stays
}

fn color_in(window: HWND, size: RECT, point: POINT) -> Option<[u8; 3]> {
    // SAFETY: every object made here is given back before the end.
    unsafe {
        let screen = GetDC(None);
        let copy = CreateCompatibleDC(Some(screen));
        let image = CreateCompatibleBitmap(screen, size.right, size.bottom);
        let before = SelectObject(copy, image.into());
        let is_drawn = PrintWindow(window, copy, PW_RENDERFULLCONTENT).as_bool();
        let [red, green, blue, _] = GetPixel(copy, point.x, point.y).0.to_le_bytes();
        SelectObject(copy, before);
        let _ = DeleteObject(image.into());
        let _ = DeleteDC(copy);
        ReleaseDC(None, screen);
        is_drawn.then_some([red, green, blue])
    }
}
