//! What the simple style draws with, in the lengths of the style.

use crate::{
    art::Symbol,
    fonts::{Letters, SYSTEM, TITLE},
    geometry::Area,
    interface::Interface,
    pen::{self, Ink, Pen},
    scene::Paint,
    smooth::{Round, Shadow},
    theme::{Color, faded},
};

/// Size of the usual letters.
pub const SIZE: f64 = 13.5;
/// Of the corners of a button, and of a panel.
pub const RADIUS: f64 = 8.0;
pub const RADIUS_LARGE: f64 = 12.0;
/// Of a line of a list.
const RADIUS_LINE: f64 = 7.0;

/// The usual letters of the panels are a little smaller in this style. The others keep their size.
fn usual(size: f64) -> f64 {
    if (size - pen::SIZE).abs() < 0.01 {
        SIZE
    } else {
        size
    }
}

impl Interface {
    /// The files of the font of the system. Without them, the letters of Brume take their place.
    pub fn set_letters(&mut self, letters: Letters) {
        self.fonts.set_letters(letters);
    }
}

impl Pen<'_> {
    /// A text in the letters of the system.
    pub fn plain(&self, color: Color) -> Ink {
        Ink {
            size: SIZE,
            ..self.cell_ink(color)
        }
        .weighing(self.colors.weight)
    }

    pub fn width(&self, text: &str, ink: Ink) -> f64 {
        self.fonts.width(text, ink.weight, ink.size)
    }

    /// Room for a text of a panel, in the style that is shown.
    pub fn measure(&self, text: &str, size: f64) -> f64 {
        if self.is_smooth() {
            // The strongest letters that a panel has.
            self.fonts.width(text, SYSTEM + 650, usual(size))
        } else {
            pen::width(text, size)
        }
    }

    /// The usual width of a letter, to know how many of them a line can hold.
    pub fn letter(&self, size: f64) -> f64 {
        if self.is_smooth() {
            0.54 * usual(size)
        } else {
            pen::width("n", size)
        }
    }

    /// The simple style is shown.
    pub fn is_smooth(&self) -> bool {
        self.state.settings.is_simple()
    }

    /// The panels ask for the letters of Brume.
    pub fn styled(&self, ink: Ink) -> Ink {
        match ink.weight {
            TITLE if self.is_smooth() => ink.weighing(700),
            weight if weight < SYSTEM && self.is_smooth() => ink.weighing(weight),
            _ => ink,
        }
    }

    /// Something behind a part of a panel: the line under the mouse, or a mark.
    pub fn touched(&mut self, area: Area, color: Color) {
        if self.is_smooth() {
            self.round(area, RADIUS_LINE, color);
        } else {
            self.fill(area, color);
        }
    }

    /// A box with a thin edge.
    pub fn lined(&mut self, area: Area, radius: f64, border: Color, inside: Color) {
        self.round(area, radius, inside);
        self.ring(area, radius, self.line(), border);
    }

    /// The start of a text, with three dots when it is too long.
    pub fn fitting(&self, text: &str, width: f64, ink: Ink) -> String {
        if self.width(text, ink) <= width {
            return text.to_owned();
        }
        let mut start = text.to_owned();
        while start.pop().is_some() {
            let shown = format!("{}…", start.trim_end());
            if self.width(&shown, ink) <= width {
                return shown;
            }
        }
        String::new()
    }

    /// The words of a text, line after line.
    pub fn wrapped(&self, text: &str, width: f64, ink: Ink) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for word in text.split(' ') {
            if let Some(line) = lines.last_mut() {
                let longer = format!("{line} {word}");
                if self.width(&longer, ink) <= width {
                    *line = longer;
                    continue;
                }
            }
            lines.push(word.to_owned());
        }
        lines
    }

    /// Width of the thin lines: whole pixels of the screen.
    pub fn line(&self) -> f64 {
        self.units.scale.round().max(1.0) / self.units.scale
    }

    /// Width of the edge of a panel.
    pub fn edge(&self) -> f64 {
        if self.is_smooth() {
            self.line()
        } else {
            self.cell()
        }
    }

    pub fn shape(&self, area: Area, radius: f64) -> Round {
        let radius = radius.min(area.width / 2.0).min(area.height / 2.0);
        Round {
            area: self.units.rect(area),
            radius: radius * self.units.scale,
        }
    }

    pub fn round(&mut self, area: Area, radius: f64, color: Color) {
        let shape = self.shape(area, radius);
        self.mark(shape.area, Paint::Round(shape, faded(color, self.strength)));
    }

    /// The edge of a box, inside of it.
    pub fn ring(&mut self, area: Area, radius: f64, line: f64, color: Color) {
        let shape = self.shape(area, radius);
        let line = self.units.pixels(line).max(1);
        let color = faded(color, self.strength);
        self.mark(shape.area, Paint::Ring(shape, line, color));
    }

    pub fn shadow(&mut self, area: Area, radius: f64, shift: f64, blur: f64) {
        let shadow = Shadow {
            of: self.shape(area, radius),
            shift: shift * self.units.scale,
            blur: blur * self.units.scale,
        };
        let color = faded(self.colors.shade, self.strength);
        self.mark(shadow.area(), Paint::Shadow(shadow, color));
    }

    /// What is chosen in the bars: a box a little above them.
    pub fn lifted(&mut self, area: Area, radius: f64) {
        self.shadow(area, radius, 1.0, 3.0);
        self.round(area, radius, self.colors.lifted);
        self.ring(area, radius, self.line(), self.colors.line);
    }

    /// An icon of `side` in the middle of `area`.
    pub fn symbol(&mut self, symbol: &'static Symbol, area: Area, side: f64, color: Color) {
        let place = self.units.rect(area.middle(side, side));
        let paint = Paint::Symbol(symbol, faded(color, self.strength));
        self.mark(place, paint);
    }
}

impl Ink {
    /// In the letters of the system.
    pub fn weighing(self, weight: u16) -> Self {
        Self {
            weight: SYSTEM + weight,
            ..self
        }
    }

    pub fn sized(self, size: f64) -> Self {
        Self { size, ..self }
    }
}
