//! The colours of Brume, which are the same on every system, and the kinds of texts.

/// Red, green and blue, from the third byte.
pub type Color = u32;

#[derive(Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub surface: Color,
    pub raised: Color,
    pub ink: Color,
    pub ink_soft: Color,
    pub line: Color,
    pub line_strong: Color,
    /// The blue of the mist: as a text, as a surface, under the mouse, and faint.
    pub lamp: Color,
    pub lamp_fill: Color,
    pub lamp_strong: Color,
    pub lamp_soft: Color,
    pub on_lamp: Color,
}

/// The same colours as in `ui/css/theme.css`.
pub const DAY: Palette = Palette {
    is_dark: false,
    surface: 0xeaeffa,
    raised: 0xfafbfd,
    ink: 0x0a0b12,
    ink_soft: 0x4b5269,
    line: 0xbecae6,
    line_strong: 0x2b3350,
    lamp: 0x1f3df0,
    lamp_fill: 0x1f3df0,
    lamp_strong: 0x1730c4,
    lamp_soft: 0xcfdcff,
    on_lamp: 0xf4f4f0,
};
pub const NIGHT: Palette = Palette {
    is_dark: true,
    surface: 0x0a0e22,
    raised: 0x1a2144,
    ink: 0xf1f3fa,
    ink_soft: 0xa6aecb,
    line: 0x2a3360,
    line_strong: 0x6b78ae,
    lamp: 0x7fb0ff,
    lamp_fill: 0x7fb0ff,
    lamp_strong: 0xa9caff,
    lamp_soft: 0x1b2a6b,
    on_lamp: 0x080a1c,
};

/// `strength` parts of `over` out of 255.
pub fn mix(under: Color, over: Color, strength: u32) -> Color {
    [16, 8, 0].iter().fold(0, |mixed, shift| {
        let part = |color: Color| color >> shift & 0xff;
        let value = (part(over) * strength + part(under) * (255 - strength) + 127) / 255;
        mixed | value << shift
    })
}

#[derive(Clone, Copy, PartialEq)]
pub enum Font {
    /// One pixel of the letters is one cell, or two.
    Title {
        is_large: bool,
    },
    Text,
    Strong,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_mixed() {
        assert_eq!(mix(0x000000, 0xffffff, 0), 0x000000);
        assert_eq!(mix(0x102030, 0x7fb0ff, 255), 0x7fb0ff);
        assert_eq!(mix(0x000000, 0xffffff, 128), 0x808080);
    }
}
