//! The drawings of `ui/art` and the icons of the sites, which are PNG files, and the pictures of the pages that were
//! closed, which are JPEG files.

use std::io::Cursor;

use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::JpegDecoder;

/// Longest side of a picture that is read. The icon of a site is far smaller.
const LARGEST: u32 = 1024;
/// The same for the picture of a page, which has the size of a window.
const LARGEST_PAGE: usize = 16_384;

/// Pixels as in a canvas: alpha, red, green and blue, already multiplied by alpha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
}

/// A drawing that moves, or a single picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawing {
    pub frames: Vec<Picture>,
    /// Milliseconds of each frame.
    pub delays: Vec<u32>,
}

/// Reads a PNG file, and all the frames of an animated one. Nothing comes from a file that is damaged, too
/// large, or of an unusual kind.
pub fn read(file: &[u8]) -> Option<Drawing> {
    read_frames(file, u32::MAX)
}

/// The same for the file of a site, which can say that it has thousands of frames: only the first one is read.
pub fn read_first(file: &[u8]) -> Option<Picture> {
    read_frames(file, 1)?.frames.pop()
}

/// Reads the picture that the engine took of a page.
pub fn read_page(file: &[u8]) -> Option<Picture> {
    let options = DecoderOptions::default()
        .set_max_width(LARGEST_PAGE)
        .set_max_height(LARGEST_PAGE)
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(file), options);
    let samples = decoder.decode().ok()?;
    let (width, height) = decoder.dimensions()?;
    let pixels: Vec<u32> = samples
        .as_chunks()
        .0
        .iter()
        .map(|&[red, green, blue]| multiplied(255, red, green, blue))
        .collect();
    let is_whole = !pixels.is_empty() && pixels.len() == width * height;
    is_whole.then_some(Picture {
        width: width as i32,
        height: height as i32,
        pixels,
    })
}

fn read_frames(file: &[u8], most: u32) -> Option<Drawing> {
    let mut decoder = png::Decoder::new(Cursor::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let header = decoder.read_header_info().ok()?;
    if header.width > LARGEST || header.height > LARGEST {
        return None;
    }
    let mut reader = decoder.read_info().ok()?;
    let (width, height) = reader.info().size();
    let count = reader
        .info()
        .animation_control()
        .map_or(1, |control| control.num_frames);
    let mut part = vec![0; reader.output_buffer_size()?];
    let mut whole = Picture {
        width: width as i32,
        height: height as i32,
        pixels: vec![0; (width * height) as usize],
    };
    let mut drawing = Drawing {
        frames: Vec::new(),
        delays: Vec::new(),
    };
    for _ in 0..count.min(most) {
        let info = reader.next_frame(&mut part).ok()?;
        // A frame only holds the part that changes, which replaces what was there.
        let (corner, delay) = match reader.info().frame_control() {
            Some(control) => {
                let unit = u32::from(control.delay_den).max(1);
                (
                    (control.x_offset, control.y_offset),
                    u32::from(control.delay_num) * 1000 / unit,
                )
            }
            None => ((0, 0), 0),
        };
        let size = info.color_type.samples();
        for (y, line) in (0..info.height).zip(part.chunks(info.line_size)) {
            let start = ((corner.1 + y) * width + corner.0) as usize;
            let row = whole.pixels.get_mut(start..start + info.width as usize)?;
            for (pixel, sample) in row.iter_mut().zip(line.chunks_exact(size)) {
                *pixel = match *sample {
                    [gray] => multiplied(255, gray, gray, gray),
                    [gray, alpha] => multiplied(alpha, gray, gray, gray),
                    [red, green, blue] => multiplied(255, red, green, blue),
                    [red, green, blue, alpha] => multiplied(alpha, red, green, blue),
                    _ => return None,
                };
            }
        }
        drawing.frames.push(whole.clone());
        drawing.delays.push(delay);
    }
    Some(drawing)
}

fn multiplied(alpha: u8, red: u8, green: u8, blue: u8) -> u32 {
    let part = |color: u8| (u32::from(color) * u32::from(alpha) + 127) / 255;
    u32::from(alpha) << 24 | part(red) << 16 | part(green) << 8 | part(blue)
}

impl Picture {
    /// The same picture in a square of `size` pixels, without changing its shape.
    pub fn fitted(&self, size: i32) -> Self {
        let longest = self.width.max(self.height).max(1);
        let scale = f64::from(longest) / f64::from(size);
        let (left, top) = (
            (f64::from(self.width) - scale * f64::from(size)) / 2.0,
            (f64::from(self.height) - scale * f64::from(size)) / 2.0,
        );
        let mut pixels = Vec::with_capacity((size * size) as usize);
        for y in 0..size {
            for x in 0..size {
                let from = (left + f64::from(x) * scale, top + f64::from(y) * scale);
                pixels.push(self.average(from, scale));
            }
        }
        Self {
            width: size,
            height: size,
            pixels,
        }
    }

    /// The same picture on a whole area, from its left and top corner. What goes too far is cut.
    pub fn covering(&self, width: i32, height: i32) -> Self {
        let scale = |length: i32, wanted: i32| f64::from(length) / f64::from(wanted.max(1));
        let scale = scale(self.width, width).min(scale(self.height, height));
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            if scale == 1.0 {
                let start = (y * self.width) as usize;
                pixels.extend_from_slice(&self.pixels[start..start + width as usize]);
                continue;
            }
            let line = (0..width).map(|x| (f64::from(x) * scale, f64::from(y) * scale));
            pixels.extend(line.map(|from| self.average(from, scale)));
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    /// The colour of a square, whose edges can cut pixels.
    fn average(&self, (left, top): (f64, f64), side: f64) -> u32 {
        let (right, bottom) = (left + side, top + side);
        let mut sums = [0.0; 4];
        for y in (top.floor().max(0.0) as i32)..(bottom.ceil() as i32).min(self.height) {
            let tall = (f64::from(y) + 1.0).min(bottom) - f64::from(y).max(top);
            for x in (left.floor().max(0.0) as i32)..(right.ceil() as i32).min(self.width) {
                let wide = (f64::from(x) + 1.0).min(right) - f64::from(x).max(left);
                let pixel = self.pixels[(y * self.width + x) as usize];
                for (sum, byte) in sums.iter_mut().zip(pixel.to_be_bytes()) {
                    *sum += f64::from(byte) * wide * tall;
                }
            }
        }
        u32::from_be_bytes(sums.map(|sum| (sum / (side * side)).round() as u8))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drawings_are_read_with_all_their_frames() {
        let moving = read(include_bytes!("../../ui/art/trait-idle.png")).unwrap();
        let still = read(include_bytes!("../../ui/art/trait-idle-still.png")).unwrap();
        assert!(moving.frames.len() > 1 && still.frames.len() == 1);
        assert_eq!((still.frames[0].width, still.frames[0].height), (36, 28));
        assert!(moving.delays.iter().all(|&delay| delay > 0));
    }

    /// The end of the file is missing: it can only be read by someone who stops before it.
    #[test]
    fn only_the_first_frame_of_an_icon_is_read() {
        let file = include_bytes!("../../ui/art/trait-idle.png");
        let first = read(file).unwrap().frames.swap_remove(0);
        assert_eq!(read_first(file), Some(first.clone()));
        let cut = &file[..file.len() * 9 / 10];
        assert!(read(cut).is_none());
        assert_eq!(read_first(cut), Some(first));
    }

    #[test]
    fn damaged_files_give_nothing() {
        let file = include_bytes!("../../ui/art/trait-signet-still.png");
        assert!(read(file).is_some());
        assert!(read(&file[..file.len() / 2]).is_none());
        assert!(read(b"<svg>").is_none());
    }

    #[test]
    fn icons_keep_their_colour_and_their_shape() {
        let red = 0xffff_0000;
        let wide = Picture {
            width: 32,
            height: 16,
            pixels: vec![red; 512],
        };
        let small = wide.fitted(16);
        assert_eq!(small.pixels[0], 0, "nothing above");
        assert_eq!(small.pixels[8 * 16 + 8], red);
        let one = Picture {
            width: 1,
            height: 1,
            pixels: vec![red],
        };
        assert!(one.fitted(20).pixels.iter().all(|&pixel| pixel == red));
    }
}
