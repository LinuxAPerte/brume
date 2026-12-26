//! The colours, the fonts and the size of the drawings, which follow the choices of the user on the desktop.

use gtk::{cairo, pango, prelude::*};

use super::{
    super::{folders, fonts},
    colors::{DAY, Font, NIGHT, Palette},
};

impl Palette {
    pub fn of_system() -> Self {
        if folders::prefers_dark() { NIGHT } else { DAY }
    }
}

/// Whether the user lets the desktop animate what the windows show.
pub fn has_animations() -> bool {
    gtk::Settings::default().is_none_or(|settings| settings.is_gtk_enable_animations())
}

/// The fonts for one size of the cells.
pub struct Look {
    pub palette: Palette,
    /// Pixels of the screen on a side of a cell, which is the pixel of the drawings.
    pub cell: i32,
    fonts: [pango::Context; 4],
}

impl Look {
    pub fn new(palette: Palette, cell: i32) -> Self {
        let title = |rows| font("Departure Mono", rows * cell, pango::Weight::Normal, false);
        let text = |weight| font("Atkinson Hyperlegible Mono", 7 * cell, weight, true);
        Self {
            palette,
            cell,
            fonts: [
                title(11),
                title(22),
                text(pango::Weight::Normal),
                text(pango::Weight::Bold),
            ],
        }
    }

    pub fn font(&self, font: Font) -> &pango::Context {
        &self.fonts[match font {
            Font::Title { is_large } => usize::from(is_large),
            Font::Text => 2,
            Font::Strong => 3,
        }]
    }
}

pub fn load_fonts() {
    fonts::load();
}

/// `height` is in pixels of the screen.
fn font(name: &str, height: i32, weight: pango::Weight, is_smooth: bool) -> pango::Context {
    let context = pangocairo::FontMap::default().create_context();
    let mut font = pango::FontDescription::new();
    // The others have the letters that this one lacks.
    font.set_family(&format!("{name}, monospace"));
    font.set_weight(weight);
    font.set_absolute_size(f64::from(height * pango::SCALE));
    context.set_font_description(Some(&font));
    if let (false, Ok(mut options)) = (is_smooth, cairo::FontOptions::new()) {
        options.set_antialias(cairo::Antialias::None);
        options.set_hint_style(cairo::HintStyle::None);
        pangocairo::functions::context_set_font_options(&context, Some(&options));
    }
    context
}
