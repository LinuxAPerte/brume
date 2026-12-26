//! Turns the outlines of the font into pixels.

use ab_glyph::{Font, FontRef, PxScale, VariableFont, point};

use super::{Glyph, Letters};

pub const FONT: &[u8] = include_bytes!("../../../installer/fonts/atkinson-hyperlegible-mono.ttf");

/// The same letters at the weight 400 only, with a name of their own, for the fields of Windows. The other file holds
/// every weight, and Windows finds it with the name of the lightest one, or takes a font of the computer that has the
/// same name. Made by `scripts/cut-font.py`.
pub const FONT_OF_FIELDS: &[u8] = include_bytes!("../../../installer/fonts/brume-mono.ttf");

const TITLES: &[u8] = include_bytes!("../../../installer/fonts/departure-mono.otf");

/// The weight that stands for the font of the titles, which is made of squares.
pub const TITLE: u16 = 0;

/// Added to a weight, it stands for the font of the system, which the simple style uses.
pub const SYSTEM: u16 = 1000;

/// The font at each weight that was asked for.
pub struct Outlines {
    weights: Vec<(u16, FontRef<'static>)>,
    letters: Letters,
}

impl Outlines {
    pub fn new() -> Self {
        Self {
            weights: vec![(400, at(400))],
            letters: || &[],
        }
    }

    pub fn set_letters(&mut self, letters: Letters) {
        self.letters = letters;
        self.weights.truncate(1);
    }

    fn font(&mut self, weight: u16) -> &FontRef<'static> {
        let known = self.weights.iter().position(|&(known, _)| known == weight);
        let index = known.unwrap_or_else(|| {
            let font = match weight.checked_sub(SYSTEM) {
                Some(weight) => of_system((self.letters)(), weight).unwrap_or_else(|| at(weight)),
                None => at(weight),
            };
            self.weights.push((weight, font));
            self.weights.len() - 1
        });
        &self.weights[index].1
    }

    /// Width of a letter, as a part of its size.
    pub fn advance(&mut self, letter: char, weight: u16) -> f64 {
        let font = self.font(weight);
        let advance = font.h_advance_unscaled(font.glyph_id(letter));
        f64::from(advance / font.units_per_em().unwrap_or(1000.0))
    }

    /// How high and how low the letters go, in the same way.
    pub fn reach(&mut self, weight: u16) -> (f64, f64) {
        let font = self.font(weight);
        let part = |length: f32| f64::from(length / font.units_per_em().unwrap_or(1000.0));
        (part(font.ascent_unscaled()), part(-font.descent_unscaled()))
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "used by `Fonts::covers`"))]
    pub fn has(&self, letter: char) -> bool {
        // An unknown letter is the glyph 0.
        letter == '\u{a0}' || self.weights[0].1.glyph_id(letter).0 != 0
    }

    pub fn draw(&mut self, letter: char, weight: u16, size: f64, offset: f64) -> Glyph {
        let font = self.font(weight);
        // The size of this library is the height of a line, not the one of the letters.
        let height = f64::from(font.height_unscaled()) * size;
        let scale =
            PxScale::from((height / f64::from(font.units_per_em().unwrap_or(1000.0))) as f32);
        let glyph = font
            .glyph_id(letter)
            .with_scale_and_position(scale, point(offset as f32, 0.0));
        let Some(outline) = font.outline_glyph(glyph) else {
            return Glyph::default();
        };
        let bounds = outline.px_bounds();
        let (width, height) = (bounds.width() as usize, bounds.height() as usize);
        let mut coverage = vec![0; width * height];
        outline.draw(|x, y, covered| {
            let place = y as usize * width + x as usize;
            let covered = (covered.clamp(0.0, 1.0) * 255.0).round() as u8;
            coverage[place] = match weight {
                TITLE if covered >= 128 => 255,
                TITLE => 0,
                _ => covered,
            };
        });
        Glyph {
            left: bounds.min.x as i32,
            top: bounds.min.y as i32,
            width,
            height,
            coverage,
        }
    }
}

fn at(weight: u16) -> FontRef<'static> {
    if weight == TITLE {
        return FontRef::try_from_slice(TITLES).expect("the font of the titles");
    }
    let mut font = FontRef::try_from_slice(FONT).expect("the font of Brume");
    font.set_variation(b"wght", f32::from(weight));
    font
}

/// The size that the letters of Windows are drawn for, in the text of a window.
const TEXT: f32 = 10.5;

/// Windows 11 has one file with every weight. Before it, there was one for each: the usual one and a thick one.
fn of_system(files: &'static [Vec<u8>], weight: u16) -> Option<FontRef<'static>> {
    let file = files
        .get(usize::from(weight > 500))
        .or_else(|| files.first())?;
    let mut font = FontRef::try_from_slice(file).ok()?;
    font.set_variation(b"wght", f32::from(weight));
    font.set_variation(b"opsz", TEXT);
    Some(font)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is typed in a field and what the bars write must be the same letters at the same places.
    #[test]
    fn the_font_of_the_fields_has_the_letters_of_the_other() {
        let (all, cut) = (at(400), FontRef::try_from_slice(FONT_OF_FIELDS).unwrap());
        assert_eq!(all.units_per_em(), cut.units_per_em());
        assert_eq!(all.height_unscaled(), cut.height_unscaled());
        assert_eq!(all.ascent_unscaled(), cut.ascent_unscaled());
        let mut count = 0;
        for letter in ('\u{20}'..='\u{2fff}').filter(|&letter| all.glyph_id(letter).0 != 0) {
            let (one, other) = (all.glyph_id(letter), cut.glyph_id(letter));
            assert_eq!(one, other, "{letter}");
            assert_eq!(all.h_advance_unscaled(one), cut.h_advance_unscaled(other));
            let bounds = |font: &FontRef<'_>| font.outline(one).map(|outline| outline.bounds);
            let (Some(one), Some(other)) = (bounds(&all), bounds(&cut)) else {
                continue;
            };
            // The points of a file are whole numbers.
            for (one, other) in [(one.min, other.min), (one.max, other.max)] {
                assert!((one.x - other.x).abs() <= 1.0, "{letter}");
                assert!((one.y - other.y).abs() <= 1.0, "{letter}");
            }
            count += 1;
        }
        assert!(count > 200, "only {count} letters");
    }
}
