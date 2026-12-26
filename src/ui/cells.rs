//! The icons of the sites drawn in a few big cells, for the style in cells. They are made here from the usual ones, and
//! only kept in memory.

use std::{cell::RefCell, collections::HashMap, io::Cursor, ops::Range};

/// How many cells the interface can ask for on a side.
pub const SIDES: [usize; 2] = [12, 16];
/// Longest side of an icon that is read. Those of the sites are far smaller.
const LARGEST: u32 = 1024;
const COLOURS: usize = 10;
/// What is fainter is around the drawing.
const FAINTEST: u8 = 40;
/// Less than that does not fill a cell.
const HALF: u8 = 118;
/// Icons kept at once. Each one takes a few hundred bytes.
const MOST: usize = 1000;

/// Red, green and blue.
type Colour = [u8; 3];
/// A PNG file, or nothing when there is none that can be drawn.
type Icon = Option<Vec<u8>>;

/// The icons already drawn, by their name and their number of cells on a side.
#[derive(Default)]
pub struct Drawn(RefCell<HashMap<(String, usize), Icon>>);

impl Drawn {
    /// The icon of this name in cells. `file` gives the usual one the first time.
    pub fn get(&self, name: &str, side: usize, file: impl FnOnce() -> Icon) -> Icon {
        let key = (name.to_owned(), side);
        let mut drawn = self.0.borrow_mut();
        if drawn.len() >= MOST && !drawn.contains_key(&key) {
            drawn.clear();
        }
        let icon = drawn.entry(key).or_insert_with(|| draw(&file()?, side));
        icon.clone()
    }

    pub fn forget(&self, name: &str) {
        self.0.borrow_mut().retain(|(known, _), _| known != name);
    }
}

struct Image {
    width: usize,
    /// Red, green, blue and alpha.
    pixels: Vec<[u8; 4]>,
}

/// Draws a PNG file in `side` × `side` cells, each one full or empty. Nothing comes from a file that is damaged, too
/// large or empty.
fn draw(file: &[u8], side: usize) -> Icon {
    let mut cells = reduce(&read(file)?, side)?;
    for (colour, _) in &mut cells {
        let grey = grey(*colour);
        *colour = colour.map(|part| away_from(grey, part, 1.35));
    }
    let greys = cells.iter().map(|(colour, _)| f32::from(grey(*colour)));
    let mean = (greys.sum::<f32>() / cells.len() as f32).round() as u8;
    for (colour, _) in &mut cells {
        *colour = colour.map(|part| away_from(mean, part, 1.18));
    }
    let full = cells.iter().filter(|(_, alpha)| *alpha > HALF);
    let palette = palette(full.map(|(colour, _)| *colour).collect())?;
    let pixels = cells.iter().flat_map(|(colour, alpha)| {
        let distance = |known: &&Colour| -> u32 {
            let parts = known
                .iter()
                .zip(colour)
                .map(|(one, other)| one.abs_diff(*other));
            parts.map(|part| u32::from(part).pow(2)).sum()
        };
        match palette.iter().min_by_key(distance) {
            Some([red, green, blue]) if *alpha > HALF => [*red, *green, *blue, 255],
            _ => [0; 4],
        }
    });
    write(&pixels.collect::<Vec<_>>(), side as u32)
}

fn read(file: &[u8]) -> Option<Image> {
    let mut decoder = png::Decoder::new(Cursor::new(file));
    let wanted = png::Transformations::EXPAND | png::Transformations::ALPHA;
    decoder.set_transformations(wanted | png::Transformations::STRIP_16);
    let header = decoder.read_header_info().ok()?;
    if header.width > LARGEST || header.height > LARGEST {
        return None;
    }
    let mut reader = decoder.read_info().ok()?;
    let mut samples = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut samples).ok()?;
    let pixels = samples.chunks_exact(info.color_type.samples());
    let pixels = pixels.map(|sample| match *sample {
        [grey, alpha] => Some([grey, grey, grey, alpha]),
        [red, green, blue, alpha] => Some([red, green, blue, alpha]),
        _ => None,
    });
    Some(Image {
        width: info.width as usize,
        pixels: pixels.collect::<Option<_>>()?,
    })
}

/// Colour and alpha of each cell. The drawing goes from one side to the other, in the middle of the square.
fn reduce(image: &Image, side: usize) -> Option<Vec<(Colour, u8)>> {
    let is_seen = |pixel: &[u8; 4]| pixel[3] > FAINTEST;
    let lines = || image.pixels.chunks_exact(image.width);
    let top = lines().position(|line| line.iter().any(is_seen))?;
    let bottom = lines().rposition(|line| line.iter().any(is_seen))? + 1;
    let starts = lines().filter_map(|line| line.iter().position(is_seen));
    let ends = lines().filter_map(|line| line.iter().rposition(is_seen));
    let (left, right) = (starts.min()?, ends.max()? + 1);
    let (width, height) = (right - left, bottom - top);
    let whole = width.max(height);
    let margin = ((whole - width) / 2, (whole - height) / 2);
    let cell = |line: usize, column: usize| {
        let (mut sum, mut full, mut count) = ([0_u32; 3], 0_u32, 0_u32);
        for y in span(line, side, whole) {
            for x in span(column, side, whole) {
                count += 1;
                let inside = (x.checked_sub(margin.0)).zip(y.checked_sub(margin.1));
                let Some((x, y)) = inside.filter(|(x, y)| *x < width && *y < height) else {
                    continue;
                };
                let [red, green, blue, alpha] = image.pixels[(top + y) * image.width + left + x];
                let alpha = u32::from(alpha);
                full += alpha;
                for (sum, part) in sum.iter_mut().zip([red, green, blue]) {
                    *sum += u32::from(part) * alpha;
                }
            }
        }
        // What cannot be seen has no colour.
        let colour = sum.map(|sum| (sum + full / 2).checked_div(full).unwrap_or(0) as u8);
        (colour, ((full + count / 2) / count) as u8)
    };
    let cells = (0..side * side).map(|index| cell(index / side, index % side));
    Some(cells.collect())
}

/// The pixels of a cell on one side of the square: whole ones, and at least one.
fn span(cell: usize, side: usize, whole: usize) -> Range<usize> {
    if whole < side {
        let nearest = (2 * cell + 1) * whole / (2 * side);
        return nearest..nearest + 1;
    }
    let edge = |cell: usize| (2 * cell * whole + side) / (2 * side);
    edge(cell)..edge(cell + 1)
}

/// As bright as the colour.
fn grey([red, green, blue]: Colour) -> u8 {
    let sum = 19_595 * u32::from(red) + 38_470 * u32::from(green) + 7_471 * u32::from(blue);
    ((sum + 0x8000) >> 16) as u8
}

fn away_from(middle: u8, part: u8, strength: f32) -> u8 {
    let middle = f32::from(middle);
    (middle + strength * (f32::from(part) - middle)) as u8
}

/// The few colours that stand for all of these: the largest set is cut in two at its middle, where its colours differ the
/// most for the eye, until there are enough sets.
fn palette(colours: Vec<Colour>) -> Option<Vec<Colour>> {
    let mut sets = vec![colours];
    while sets.len() < COLOURS {
        let has_several = |(_, set): &(usize, &Vec<Colour>)| set.iter().any(|one| *one != set[0]);
        let largest = (sets.iter().enumerate())
            .filter(has_several)
            .max_by_key(|(_, set)| set.len());
        let Some((largest, _)) = largest else { break };
        let mut set = sets.swap_remove(largest);
        let width = |part: &usize| {
            let parts = || set.iter().map(|colour| u32::from(colour[*part]));
            let width = parts().max().unwrap_or(0) - parts().min().unwrap_or(0);
            width * [77, 150, 29][*part]
        };
        let part = (0..3).max_by_key(width)?;
        set.sort_unstable_by_key(|colour| colour[part]);
        let middle = set[set.len() / 2][part];
        let end = set.partition_point(|colour| colour[part] <= middle);
        let cut = if end < set.len() {
            end
        } else {
            set.partition_point(|colour| colour[part] < middle)
        };
        sets.push(set.split_off(cut));
        sets.push(set);
    }
    let mean = |set: &Vec<Colour>| {
        let count = set.len();
        let parts = |part: usize| set.iter().map(move |colour| usize::from(colour[part]));
        let sum = |part| parts(part).sum::<usize>();
        (count > 0).then(|| [0, 1, 2].map(|part| ((sum(part) + count / 2) / count) as u8))
    };
    sets.iter().map(mean).collect()
}

fn write(pixels: &[u8], side: u32) -> Icon {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, side, side);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(pixels).ok()?;
    writer.finish().ok()?;
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ten lines of thirty pixels, in the middle of a file that is empty around them.
    fn flag() -> Vec<u8> {
        let pixels = (0..20 * 40).flat_map(|index| match (index / 40, index % 40) {
            (5..15, column @ 5..35) => [column as u8 * 7, 40, 90, 255],
            // The shadow does not count.
            _ => [0, 0, 0, FAINTEST],
        });
        file(png::ColorType::Rgba, (40, 20), &pixels.collect::<Vec<_>>())
    }

    fn file(color: png::ColorType, (width, height): (u32, u32), samples: &[u8]) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, width, height);
        encoder.set_color(color);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(samples).unwrap();
        drop(writer);
        file
    }

    #[test]
    fn an_icon_has_a_few_colours_in_cells_that_are_full_or_empty() {
        for (side, lines) in SIDES.into_iter().zip([4..8, 5..11]) {
            let icon = read(&draw(&flag(), side).unwrap()).unwrap();
            assert_eq!((icon.width, icon.pixels.len()), (side, side * side));
            for (index, pixel) in icon.pixels.iter().enumerate() {
                let is_full = lines.contains(&(index / side));
                assert_eq!(pixel[3], if is_full { 255 } else { 0 }, "{index}");
            }
            let colours: std::collections::BTreeSet<_> = icon.pixels.iter().collect();
            assert_eq!(colours.len(), COLOURS + 1);
        }
    }

    #[test]
    fn a_tiny_icon_and_one_without_colours_are_drawn() {
        for (color, samples) in [
            (png::ColorType::Grayscale, vec![200; 9]),
            (png::ColorType::GrayscaleAlpha, vec![200; 18]),
            (png::ColorType::Rgb, vec![200; 27]),
        ] {
            let icon = read(&draw(&file(color, (3, 3), &samples), 12).unwrap()).unwrap();
            assert_eq!(icon.pixels, [[200, 200, 200, 255]; 144], "{color:?}");
        }
    }

    #[test]
    fn nothing_comes_from_a_file_that_cannot_be_drawn() {
        let sized = |width: u32, height: u32| {
            let mut file = flag();
            file[16..20].copy_from_slice(&width.to_be_bytes());
            file[20..24].copy_from_slice(&height.to_be_bytes());
            let mut sum = flate2::Crc::new();
            sum.update(&file[12..29]);
            file[29..33].copy_from_slice(&sum.sum().to_be_bytes());
            file
        };
        assert!(draw(&sized(40, 20), 12).is_some());
        for (width, height) in [(0, 0), (LARGEST + 1, 1), (0x7fff_ffff, 0x7fff_ffff)] {
            assert_eq!(draw(&sized(width, height), 12), None, "{width}");
        }
        let empty = file(png::ColorType::GrayscaleAlpha, (4, 4), &[FAINTEST; 32]);
        for wrong in [&empty, &flag()[..60], b"", b"<svg/>"] {
            assert_eq!(draw(wrong, 12), None);
        }
    }

    #[test]
    fn an_icon_is_drawn_once_until_it_is_forgotten() {
        let drawn = Drawn::default();
        let first = drawn.get("a", 12, || Some(flag()));
        assert!(first.is_some());
        assert_eq!(drawn.get("a", 12, || panic!()), first);
        assert_ne!(drawn.get("a", 16, || Some(flag())), first);
        assert_eq!(drawn.get("b", 12, || Some(vec![1])), None);
        assert_eq!(drawn.get("b", 12, || panic!()), None);
        drawn.forget("a");
        assert_eq!(drawn.get("a", 12, || None), None);
        for name in 0..2 * MOST {
            drawn.get(&name.to_string(), 12, || None);
        }
        assert!(drawn.0.borrow().len() <= MOST);
    }
}
