//! The colours, the fonts and the size of the drawings, which follow the choices of the user in Windows.

use windows::{
    Win32::{
        Foundation::COLORREF,
        Graphics::Gdi::{
            AddFontMemResourceEx, CLIP_DEFAULT_PRECIS, COLOR_BTNFACE, COLOR_GRAYTEXT,
            COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, CreateFontW,
            CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_QUALITY, DeleteObject, FF_MODERN,
            FIXED_PITCH, FONT_QUALITY, GetSysColor, HBRUSH, HFONT, NONANTIALIASED_QUALITY,
            OUT_DEFAULT_PRECIS, SYS_COLOR_INDEX,
        },
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            WindowsAndMessaging::{
                SPI_GETCLIENTAREAANIMATION, SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_ACTION,
                SystemParametersInfoW,
            },
        },
    },
    core::{BOOL, PCWSTR, w},
};

use super::{
    super::registry::{Registry, Value},
    colors::{Color, DAY, Font, NIGHT, Palette},
};

impl Palette {
    pub fn of_system() -> Self {
        if has_high_contrast() {
            return Self::of_high_contrast();
        }
        const PLACE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
        let values = Registry::CurrentUser.read(PLACE, &["AppsUseLightTheme"]);
        let is_dark =
            values.is_ok_and(|values| values.iter().any(|(_, value)| *value == Value::Number(0)));
        if is_dark { NIGHT } else { DAY }
    }

    fn of_high_contrast() -> Self {
        let (surface, ink) = (system(COLOR_WINDOW), system(COLOR_WINDOWTEXT));
        let (chosen, on_chosen) = (system(COLOR_HIGHLIGHT), system(COLOR_HIGHLIGHTTEXT));
        Self {
            is_dark: (surface & 0xff) + (surface >> 8 & 0xff) + (surface >> 16) < 3 * 128,
            surface,
            raised: surface,
            ink,
            ink_soft: ink,
            line: system(COLOR_GRAYTEXT),
            line_strong: ink,
            lamp: chosen,
            lamp_fill: chosen,
            lamp_strong: chosen,
            lamp_soft: system(COLOR_BTNFACE),
            on_lamp: on_chosen,
        }
    }
}

/// Windows writes blue in the highest of the three bytes.
pub fn to_windows(color: Color) -> COLORREF {
    COLORREF((color & 0xff) << 16 | color & 0xff00 | color >> 16 & 0xff)
}

fn system(index: SYS_COLOR_INDEX) -> Color {
    // SAFETY: plain query.
    let color = unsafe { GetSysColor(index) };
    to_windows(color).0
}

fn has_high_contrast() -> bool {
    let mut contrast = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    let size = contrast.cbSize;
    query(SPI_GETHIGHCONTRAST, size, &mut contrast) && contrast.dwFlags.contains(HCF_HIGHCONTRASTON)
}

/// Whether the user lets Windows animate what the windows show.
pub fn has_animations() -> bool {
    let mut is_on = BOOL(1);
    query(SPI_GETCLIENTAREAANIMATION, 0, &mut is_on);
    is_on.as_bool()
}

/// `answer` has the type that Windows documents for this action.
fn query<T>(action: SYSTEM_PARAMETERS_INFO_ACTION, size: u32, answer: &mut T) -> bool {
    // SAFETY: the answer goes in a value of the right type, that outlives the call.
    unsafe {
        SystemParametersInfoW(
            action,
            size,
            Some((&raw mut *answer).cast()),
            Default::default(),
        )
    }
    .is_ok()
}

/// The fonts and the brushes for one size of the cells.
pub struct Look {
    pub palette: Palette,
    /// Pixels of the screen on a side of a cell, which is the pixel of the drawings.
    pub cell: i32,
    fonts: [HFONT; 4],
    /// The background of the texts, on the window and on a card.
    pub brushes: [HBRUSH; 2],
}

impl Look {
    pub fn new(palette: Palette, cell: i32) -> Self {
        let title = |rows| {
            font(
                w!("Departure Mono"),
                rows * cell,
                400,
                NONANTIALIASED_QUALITY,
            )
        };
        let text = |weight| {
            let name = w!("Atkinson Hyperlegible Mono");
            font(name, 7 * cell, weight, DEFAULT_QUALITY)
        };
        // SAFETY: plain calls. `drop` deletes the brushes.
        let brush = |color| unsafe { CreateSolidBrush(to_windows(color)) };
        Self {
            palette,
            cell,
            fonts: [title(11), title(22), text(400), text(700)],
            brushes: [brush(palette.surface), brush(palette.raised)],
        }
    }

    pub fn font(&self, font: Font) -> HFONT {
        self.fonts[match font {
            Font::Title { is_large } => usize::from(is_large),
            Font::Text => 2,
            Font::Strong => 3,
        }]
    }
}

impl Drop for Look {
    fn drop(&mut self) {
        // SAFETY: this look made them, and the controls that used them have received others or are gone.
        unsafe {
            for font in self.fonts {
                let _ = DeleteObject(font.into());
            }
            for brush in self.brushes {
                let _ = DeleteObject(brush.into());
            }
        }
    }
}

/// Gives the fonts of Brume to this program only. Without them, Windows uses another one.
pub fn load_fonts() {
    for file in [
        include_bytes!("../../../../fonts/departure-mono.otf").as_slice(),
        include_bytes!("../../../../fonts/atkinson-hyperlegible-mono.ttf"),
    ] {
        let mut count = 0;
        // SAFETY: Windows copies the font. The count goes in a value that outlives the call.
        unsafe {
            AddFontMemResourceEx(
                file.as_ptr().cast(),
                file.len() as u32,
                None,
                &raw mut count,
            );
        }
    }
}

fn font(name: PCWSTR, height: i32, weight: i32, quality: FONT_QUALITY) -> HFONT {
    // SAFETY: the name is zero-terminated. The owner of the look deletes the font.
    unsafe {
        CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            quality,
            u32::from(FIXED_PITCH.0 | FF_MODERN.0),
            name,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_turned_round() {
        assert_eq!(to_windows(0x1f3df0).0, 0xf03d1f);
    }
}
