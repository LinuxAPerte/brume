//! The letters. Atkinson Hyperlegible Mono covers the Latin alphabet; the system draws the other texts.

mod outline;
pub mod ramp;

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use crate::{art::Symbol, symbols, theme::Color};

pub use outline::{FONT, FONT_OF_FIELDS, Outlines, SYSTEM, TITLE};
use ramp::Ramp;

/// A letter as pixels, placed from its origin on the line.
#[derive(Debug, Default)]
pub struct Glyph {
    pub left: i32,
    pub top: i32,
    pub width: usize,
    pub height: usize,
    /// How much of each pixel is covered.
    pub coverage: Vec<u8>,
}

/// Gives the files of the font of the system. They are only read when a text is written with it.
pub type Letters = fn() -> &'static [Vec<u8>];

/// Every letter of the font has the same width, as a part of its size.
pub const ADVANCE: f64 = 0.632;

/// The same for the font of a weight.
pub const fn advance(weight: u16) -> f64 {
    if weight == TITLE { 7.0 / 11.0 } else { ADVANCE }
}

/// Places of a letter between two pixels.
const STEPS: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    letter: char,
    weight: u16,
    /// Hundredths of a pixel.
    size: u32,
    step: u8,
}

/// Draws each letter once.
pub struct Fonts {
    outlines: RefCell<Outlines>,
    glyphs: RefCell<HashMap<Key, Rc<Glyph>>>,
    /// Of the letters of the system, by letter and weight.
    advances: RefCell<HashMap<(char, u16), f64>>,
    /// The icons of the simple style, by path and size.
    symbols: RefCell<HashMap<(&'static str, i32), Rc<Glyph>>>,
    ramps: RefCell<HashMap<Color, Rc<Ramp>>>,
}

impl Fonts {
    pub fn new() -> Self {
        Self {
            outlines: RefCell::new(Outlines::new()),
            glyphs: RefCell::default(),
            advances: RefCell::default(),
            symbols: RefCell::default(),
            ramps: RefCell::default(),
        }
    }

    pub fn set_letters(&self, letters: Letters) {
        self.outlines.borrow_mut().set_letters(letters);
        self.advances.borrow_mut().clear();
        self.clear();
    }

    /// The letter to draw at `x`, and the pixel of its origin.
    pub fn glyph(&self, letter: char, weight: u16, size: f64, x: f64) -> (Rc<Glyph>, i32) {
        let place = (x * STEPS).round();
        let origin = (place / STEPS).floor();
        let key = Key {
            letter,
            weight,
            size: (size * 100.0).round() as u32,
            step: (place - origin * STEPS) as u8,
        };
        let mut glyphs = self.glyphs.borrow_mut();
        let glyph = glyphs.entry(key).or_insert_with(|| {
            let offset = f64::from(key.step) / STEPS;
            Rc::new(
                self.outlines
                    .borrow_mut()
                    .draw(letter, weight, size, offset),
            )
        });
        (glyph.clone(), origin as i32)
    }

    pub fn symbol(&self, symbol: &'static Symbol, size: i32) -> Rc<Glyph> {
        let mut known = self.symbols.borrow_mut();
        let symbol = known
            .entry((symbol.path, size))
            .or_insert_with(|| Rc::new(symbols::draw(symbol, size)));
        symbol.clone()
    }

    /// How heavy the letters of this colour are.
    pub fn ramp(&self, weight: u16, color: Color) -> Rc<Ramp> {
        let mut known = self.ramps.borrow_mut();
        // The letters of Brume are drawn as they are: they share one place, that no opaque colour has.
        let (key, ramp) = if weight < SYSTEM {
            (0, None)
        } else {
            (color | 0xff00_0000, Some(color))
        };
        let new = || Rc::new(ramp.map_or(ramp::PLAIN, ramp::of));
        known.entry(key).or_insert_with(new).clone()
    }

    /// Width of a letter, as a part of its size.
    pub fn advance(&self, letter: char, weight: u16) -> f64 {
        if weight < SYSTEM {
            return advance(weight);
        }
        let mut known = self.advances.borrow_mut();
        let read = || self.outlines.borrow_mut().advance(letter, weight);
        *known.entry((letter, weight)).or_insert_with(read)
    }

    /// Width of a text, in the unit of `size`.
    pub fn width(&self, text: &str, weight: u16, size: f64) -> f64 {
        if weight < SYSTEM {
            return text.chars().count() as f64 * (advance(weight) * size);
        }
        text.chars()
            .map(|letter| self.advance(letter, weight) * size)
            .sum()
    }

    /// Where the letters stand in a line, in pixels: from the top of the line to their base.
    pub fn base(&self, weight: u16, size: f64, line: f64, scale: f64) -> f64 {
        let (up, down) = match weight {
            TITLE => (1.0, 150.0 / 550.0),
            SYSTEM.. => self.outlines.borrow_mut().reach(weight),
            _ => (0.984, 0.316),
        };
        // The engines round both parts of the font to whole pixels, then share what is left of the line.
        let ascent = (up * size * scale).round();
        let descent = (down * size * scale).round();
        ((line * scale - ascent - descent) / 2.0).floor() + ascent
    }

    /// The font has all the letters of `text`.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the system will draw the other texts")
    )]
    pub fn covers(&self, text: &str) -> bool {
        let outlines = self.outlines.borrow();
        text.chars().all(|letter| outlines.has(letter))
    }

    /// Forgets the letters, whose size changed.
    pub fn clear(&self) {
        self.glyphs.borrow_mut().clear();
        self.symbols.borrow_mut().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_drawn_once_for_each_place() {
        let fonts = Fonts::new();
        let (first, x) = fonts.glyph('é', 400, 13.0, 10.1);
        let (second, y) = fonts.glyph('é', 400, 13.0, 30.05);
        assert_eq!((x, y), (10, 30));
        assert!(Rc::ptr_eq(&first, &second));
        let (third, z) = fonts.glyph('é', 400, 13.0, 9.95);
        assert_eq!(z, 10);
        assert!(Rc::ptr_eq(&first, &third));
        assert!(first.coverage.iter().any(|&covered| covered > 200));
    }

    #[test]
    fn the_font_knows_the_latin_letters_only() {
        let fonts = Fonts::new();
        assert!(fonts.covers("L’été à Łódź, œuf « 100 % » €"));
        for text in ["Привет", "海", "سلام", "🐚"] {
            assert!(!fonts.covers(text), "{text}");
        }
    }

    #[test]
    fn thick_letters_cover_more() {
        let fonts = Fonts::new();
        let ink = |weight| -> u32 {
            let (glyph, _) = fonts.glyph('n', weight, 26.0, 0.0);
            glyph
                .coverage
                .iter()
                .map(|&covered| u32::from(covered))
                .sum()
        };
        assert!(ink(350) < ink(400) && ink(400) < ink(650));
    }
}
