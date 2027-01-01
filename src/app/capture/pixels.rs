//! Cuts a part of a picture.

use std::io::Cursor;

use super::Area;

/// Red, green, blue and opacity of each point, and the same picture as a file.
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub colors: Vec<u8>,
    pub png: Vec<u8>,
}

impl Pixels {
    /// `None` for a picture that cannot be read, or without any point in this area.
    pub fn read(file: &[u8], area: Option<Area>) -> Option<Self> {
        let mut decoder = png::Decoder::new(Cursor::new(file));
        decoder.set_transformations(
            png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
        );
        let mut reader = decoder.read_info().ok()?;
        let mut whole = vec![0; reader.output_buffer_size()?];
        let info = reader.next_frame(&mut whole).ok()?;
        if info.color_type != png::ColorType::Rgba {
            return None;
        }
        let [left, top, width, height] = area.unwrap_or([0, 0, info.width, info.height]);
        let width = width.min(info.width.checked_sub(left)?);
        let height = height.min(info.height.checked_sub(top)?);
        if width == 0 || height == 0 {
            return None;
        }
        if (width, height) == (info.width, info.height) {
            return Some(Self {
                width,
                height,
                colors: whole,
                png: file.to_vec(),
            });
        }
        let lines = whole.chunks_exact(info.line_size);
        let lines = lines.skip(top as usize).take(height as usize);
        let part = left as usize * 4..(left + width) as usize * 4;
        let colors: Vec<u8> = lines
            .flat_map(|line| &line[part.clone()])
            .copied()
            .collect();
        let png = written(width, height, &colors)?;
        Some(Self {
            width,
            height,
            colors,
            png,
        })
    }
}

fn written(width: u32, height: u32, colors: &[u8]) -> Option<Vec<u8>> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(colors).ok()?;
    writer.finish().ok()?;
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_of_a_picture_keeps_its_points() {
        // Each point has its column, its line and a color of its own.
        let point = |x: u32, y: u32| [x as u8, y as u8, 7, 255];
        let all = |xs: std::ops::Range<u32>, ys: std::ops::Range<u32>| -> Vec<u8> {
            ys.flat_map(|y| xs.clone().flat_map(move |x| point(x, y)))
                .collect()
        };
        let file = written(9, 5, &all(0..9, 0..5)).unwrap();
        let read = |area| Pixels::read(&file, area);
        let part = read(Some([2, 1, 3, 2])).unwrap();
        assert_eq!((part.width, part.height), (3, 2));
        assert_eq!(part.colors, all(2..5, 1..3));
        assert_eq!(Pixels::read(&part.png, None).unwrap().colors, part.colors);
        // The frame goes further than the picture.
        let end = read(Some([7, 3, 50, 50])).unwrap();
        assert_eq!(end.colors, all(7..9, 3..5));
        assert!(read(None).unwrap().png == file);
        for wrong in [[9, 0, 1, 1], [0, 0, 0, 3], [40, 40, 1, 1]] {
            assert!(read(Some(wrong)).is_none(), "{wrong:?}");
        }
        assert!(Pixels::read(b"no picture", None).is_none());
    }
}
