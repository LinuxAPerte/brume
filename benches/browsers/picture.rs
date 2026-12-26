//! What a browser shows, read from outside: the same way for every browser, whatever it draws with.
//! Everything here must run on the desktop of the browser, where its windows are alone.

use std::collections::HashMap;

use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject,
    },
    Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow},
    UI::{
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
        WindowsAndMessaging::{
            FindWindowExW, GetLayeredWindowAttributes, GetWindowRect, IsWindowVisible,
        },
    },
};

/// Draws the content made by the graphics card too. Missing from the `windows` crate.
const PW_RENDERFULLCONTENT: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(2);
/// Points read in each picture.
const ACROSS: usize = 64;
const DOWN: usize = 48;
/// The help texts and the lists are smaller than this.
const SMALLEST: (i32, i32) = (700, 500);

type Color = [u8; 3];

pub struct Picture(Vec<Color>);

impl Picture {
    /// `None` when no window can be drawn now.
    pub fn take() -> Option<Self> {
        let (window, width, height) = window_on_top()?;
        let pixels = pixels(window, width, height)?;
        let points = (0..ACROSS * DOWN).map(|point| {
            let x = (point % ACROSS * 2 + 1) * width as usize / (ACROSS * 2);
            let y = (point / ACROSS * 2 + 1) * height as usize / (DOWN * 2);
            let [blue, green, red, _] = pixels[y * width as usize + x];
            [red, green, blue]
        });
        Some(Self(points.collect()))
    }

    /// Points that have this colour.
    pub fn points_in(&self, color: Color) -> Vec<usize> {
        let points = 0..self.0.len();
        points
            .filter(|&point| is_close(self.0[point], color))
            .collect()
    }

    /// The most common colour among `points`, and how many of them show something else than it and than
    /// `front`: a text, an image, a block.
    pub fn content(&self, points: &[usize], front: Color) -> (Color, usize) {
        let mut counts: HashMap<Color, usize> = HashMap::new();
        for &point in points {
            *counts.entry(self.0[point]).or_default() += 1;
        }
        let common = counts.into_iter().max_by_key(|&(_, count)| count);
        let common = common.map_or(front, |(color, _)| color);
        let is_mark =
            |&&point: &&usize| !is_close(self.0[point], common) && !is_close(self.0[point], front);
        (common, points.iter().filter(is_mark).count())
    }
}

fn is_close(one: Color, other: Color) -> bool {
    gap(one, other) <= 12
}

/// Largest difference between two channels.
fn gap(one: Color, other: Color) -> u8 {
    let gaps = one.iter().zip(other).map(|(a, b)| a.abs_diff(b));
    gaps.max().unwrap_or(0)
}

/// On an HDR screen, the engines switch between two ways of drawing, and one of them is read several
/// times brighter than the other: every channel is then multiplied by the same number, up to white.
pub fn is_same(one: Color, other: Color) -> bool {
    let (dark, bright) = if one.iter().map(|&a| u32::from(a)).sum::<u32>()
        <= other.iter().map(|&a| u32::from(a)).sum()
    {
        (one, other)
    } else {
        (other, one)
    };
    let gains = (20..=40).map(|gain| f64::from(gain) / 10.0);
    // The dark theme of a site can be very near the one of the waiting screen of Brume.
    gap(dark, bright) <= 3
        || gains
            .map(|gain| dark.map(|channel| brighter(channel, gain)))
            .any(|dark| gap(dark, bright) <= 2)
}

/// Multiplies the light of an sRGB channel.
fn brighter(channel: u8, gain: f64) -> u8 {
    let value = f64::from(channel) / 255.0;
    let light = if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    };
    let light = (light * gain).min(1.0);
    let value = if light <= 0.0031308 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    };
    (value * 255.0).round() as u8
}

/// The window that a user would see, a picture put above the browser included, with its size.
pub fn window_on_top() -> Option<(HWND, i32, i32)> {
    let mut last = None;
    // SAFETY: plain queries, and a setting that only concerns this thread. A window that disappears
    // meanwhile only gives an error.
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        loop {
            // From the front to the back.
            let window = FindWindowExW(None, last, None, None).ok()?;
            last = Some(window);
            let mut size = RECT::default();
            let mut alpha = 255;
            let _ = GetLayeredWindowAttributes(window, None, Some(&mut alpha), None);
            let is_seen = IsWindowVisible(window).as_bool() && alpha > 0;
            if !is_seen || GetWindowRect(window, &mut size).is_err() {
                continue;
            }
            let (width, height) = (size.right - size.left, size.bottom - size.top);
            if width >= SMALLEST.0 && height >= SMALLEST.1 {
                return Some((window, width, height));
            }
        }
    }
}

/// Blue, green and red of each pixel, line after line.
fn pixels(window: HWND, width: i32, height: i32) -> Option<Vec<[u8; 4]>> {
    let mut pixels = vec![[0; 4]; (width * height) as usize];
    let mut format = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // The first line is the one at the top.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: the buffer has the size that the format describes, and every object made here is given
    // back before the end.
    unsafe {
        let screen = GetDC(None);
        let copy = CreateCompatibleDC(Some(screen));
        let image = CreateCompatibleBitmap(screen, width, height);
        let before = SelectObject(copy, image.into());
        let is_drawn = PrintWindow(window, copy, PW_RENDERFULLCONTENT).as_bool();
        SelectObject(copy, before);
        let buffer = Some(pixels.as_mut_ptr().cast());
        let lines = height as u32;
        let read = GetDIBits(copy, image, 0, lines, buffer, &mut format, DIB_RGB_COLORS);
        let _ = DeleteObject(image.into());
        let _ = DeleteDC(copy);
        ReleaseDC(None, screen);
        (is_drawn && read == height).then_some(pixels)
    }
}
