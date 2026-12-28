//! The pictures of Brume in each style, made smaller for the page that shows them.

use std::{cell::RefCell, io::Cursor, rc::Rc};

use super::View;
use crate::styles::Style;

/// `tests/browser/portraits/sites.rs` makes them again with the real program.
const FILES: [[&[u8]; 2]; 2] = [
    [
        include_bytes!("../../../images/simple-light.png"),
        include_bytes!("../../../images/simple-dark.png"),
    ],
    [
        include_bytes!("../../../images/pixel-light.png"),
        include_bytes!("../../../images/pixel-dark.png"),
    ],
];

/// Red, green and blue of each pixel, line after line.
struct Picture {
    width: usize,
    height: usize,
    colours: Vec<[f32; 3]>,
}

impl Picture {
    /// Nothing if the file is not one that this program can read.
    fn read(file: &[u8]) -> Option<Self> {
        let mut reader = png::Decoder::new(Cursor::new(file)).read_info().ok()?;
        let mut bytes = vec![0; reader.output_buffer_size()?];
        let frame = reader.next_frame(&mut bytes).ok()?;
        let is_known =
            (frame.color_type, frame.bit_depth) == (png::ColorType::Rgb, png::BitDepth::Eight);
        is_known.then(|| Self {
            width: frame.width as usize,
            height: frame.height as usize,
            colours: (bytes.as_chunks().0.iter())
                .map(|pixel: &[u8; 3]| pixel.map(f32::from))
                .collect(),
        })
    }

    /// Each line gives a column, so that two calls make both sides smaller. A new pixel is the mean of those that it covers.
    fn turned_and_reduced(&self, length: usize) -> Self {
        let step = self.width as f32 / length as f32;
        let mut colours = vec![[0.0; 3]; length * self.height];
        for (y, line) in self.colours.chunks_exact(self.width).enumerate() {
            for x in 0..length {
                let (start, end) = (x as f32 * step, (x + 1) as f32 * step);
                let mean = &mut colours[x * self.height + y];
                let covered = line.iter().enumerate().skip(start as usize);
                for (at, colour) in covered.take_while(|(at, _)| (*at as f32) < end) {
                    let part = (end.min(at as f32 + 1.0) - start.max(at as f32)) / step;
                    for (sum, value) in mean.iter_mut().zip(colour) {
                        *sum += value * part;
                    }
                }
            }
        }
        Self {
            width: self.height,
            height: length,
            colours,
        }
    }
}

/// Width and height of every picture.
pub fn size() -> (i32, i32) {
    let info = png::Decoder::new(Cursor::new(FILES[0][0])).read_info();
    info.map_or((16, 10), |reader| {
        let (width, height) = reader.info().size();
        (width as i32, height as i32)
    })
}

/// A picture of this size, in the colours of a canvas.
type Reduced = ((Style, bool, (i32, i32)), Rc<[u32]>);

/// The last pictures that were reduced: the page draws the same ones again and again.
#[derive(Default)]
pub struct Pictures(RefCell<Vec<Reduced>>);

/// Both styles, light and dark, small and large.
const KEPT: usize = 8;

impl Pictures {
    /// Reads those of a page before its first frame.
    pub fn prepare(&self, view: View, is_dark: bool, size: (i32, i32)) {
        let styles = match view {
            View::None => &[][..],
            View::Choices => &Style::ALL,
            View::Rising(style) => &[style],
        };
        for &style in styles {
            self.get(style, is_dark, size);
        }
    }

    pub fn get(&self, style: Style, is_dark: bool, size: (i32, i32)) -> Option<Rc<[u32]>> {
        let wanted = (style, is_dark, size);
        let mut kept = self.0.borrow_mut();
        if let Some((_, picture)) = kept.iter().find(|(known, _)| *known == wanted) {
            return Some(picture.clone());
        }
        let picture = Picture::read(FILES[style as usize][usize::from(is_dark)])?
            .turned_and_reduced(usize::try_from(size.0).ok()?)
            .turned_and_reduced(usize::try_from(size.1).ok()?);
        let colour = |[red, green, blue]: &[f32; 3]| {
            let byte = |value: f32| value.round() as u32;
            byte(*red) << 16 | byte(*green) << 8 | byte(*blue)
        };
        let picture: Rc<[u32]> = picture.colours.iter().map(colour).collect();
        kept.truncate(KEPT - 1);
        kept.insert(0, (wanted, picture.clone()));
        Some(picture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_smaller_picture_keeps_its_places_and_its_colours() {
        let picture = Picture {
            width: 4,
            height: 2,
            colours: [0.0, 100.0, 200.0, 200.0, 0.0, 100.0, 200.0, 200.0]
                .map(|value| [value; 3])
                .to_vec(),
        };
        let reduced = picture.turned_and_reduced(2).turned_and_reduced(1);
        assert_eq!((reduced.width, reduced.height), (2, 1));
        assert_eq!(reduced.colours, [[50.0; 3], [200.0; 3]]);
    }

    #[test]
    fn every_picture_can_be_read_and_has_the_same_size() {
        let (width, height) = size();
        for file in FILES.as_flattened() {
            let picture = Picture::read(file).unwrap();
            assert_eq!(
                (picture.width, picture.height),
                (width as usize, height as usize)
            );
        }
        let pictures = Pictures::default();
        let light = pictures.get(Style::Pixel, false, (160, 100)).unwrap();
        assert_eq!(light.len(), 16_000);
        assert!(light != pictures.get(Style::Pixel, true, (160, 100)).unwrap());
    }
}
