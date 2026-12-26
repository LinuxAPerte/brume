//! The colours of `ui/css/theme.css`. A test compares them.

/// Alpha, red, green and blue, from the highest byte.
pub type Color = u32;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Light,
    Dark,
    Contrast(Contrast),
}

/// The few colours that the user chose in the system to read better. They win over those of Brume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contrast {
    pub paper: Color,
    pub ink: Color,
    pub link: Color,
    pub selection: Color,
    pub on_selection: Color,
}

#[derive(Clone, Copy)]
pub struct Colors {
    pub mist: Color,
    pub surface: Color,
    pub raised: Color,
    pub ink: Color,
    pub ink_soft: Color,
    pub line: Color,
    pub line_strong: Color,
    pub hover: Color,
    pub press: Color,
    pub lamp: Color,
    pub lamp_fill: Color,
    pub on_lamp: Color,
    pub lamp_soft: Color,
    pub lamp_strong: Color,
    /// The lower edge of the button that matters the most.
    pub lamp_edge: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub shade: Color,
    /// The lower edge of the buttons, which look like keys.
    pub key_edge: Color,
    /// Behind a field and what looks like one, and behind what is lifted from the bars. Only the simple style shows them.
    pub field: Color,
    pub lifted: Color,
    /// Behind a card in the page.
    pub inside: Color,
    pub is_dark: bool,
    /// Light letters look thicker than dark ones.
    pub weight: u16,
}

/// The colour that Windows gives to the button that closes a window.
pub const CLOSE: Color = 0xffc4_2b1c;
pub const WHITE: Color = 0xffff_ffff;

const LIGHT: Colors = Colors {
    mist: 0xffdc_e4f7,
    surface: 0xffea_effa,
    raised: 0xfffa_fbfd,
    ink: 0xff0a_0b12,
    ink_soft: 0xff4b_5269,
    line: 0xffbe_cae6,
    line_strong: 0xff2b_3350,
    hover: 0x140a_0b12,
    press: 0x260a_0b12,
    lamp: 0xff1f_3df0,
    lamp_fill: 0xff1f_3df0,
    on_lamp: 0xfff4_f4f0,
    lamp_soft: 0xffcf_dcff,
    lamp_strong: 0xff17_30c4,
    lamp_edge: 0xff13_28a0,
    danger: 0xffb3_261e,
    danger_soft: 0xfffa_d5ce,
    shade: 0x3308_0a1c,
    key_edge: 0xffc9_d3ec,
    field: 0xffea_effa,
    lifted: 0xfffa_fbfd,
    inside: 0xfffa_fbfd,
    is_dark: false,
    weight: 400,
};

const DARK: Colors = Colors {
    mist: 0xff10_152e,
    surface: 0xff0a_0e22,
    raised: 0xff1a_2144,
    ink: 0xfff1_f3fa,
    ink_soft: 0xffa6_aecb,
    line: 0xff2a_3360,
    line_strong: 0xff6b_78ae,
    hover: 0x17f1_f3fa,
    press: 0x2bf1_f3fa,
    lamp: 0xff7f_b0ff,
    lamp_fill: 0xff7f_b0ff,
    on_lamp: 0xff08_0a1c,
    lamp_soft: 0xff1b_2a6b,
    lamp_strong: 0xffa9_caff,
    lamp_edge: 0xff4f_82d8,
    danger: 0xffff_8a75,
    danger_soft: 0xff4a_2030,
    shade: 0x7300_0000,
    key_edge: 0xff0e_1430,
    field: 0xff0a_0e22,
    lifted: 0xff1a_2144,
    inside: 0xff1a_2144,
    is_dark: true,
    weight: 350,
};

impl Theme {
    pub fn colors(self) -> Colors {
        match self {
            Self::Light => LIGHT,
            Self::Dark => DARK,
            Self::Contrast(contrast) => contrast.colors(),
        }
    }
}

/// How far a text must be from what is behind it, for somebody who sees badly.
const READABLE: f64 = 7.0;
/// The least for anybody.
const VISIBLE: f64 = 4.5;

impl Contrast {
    fn colors(self) -> Colors {
        let Self { paper, ink, .. } = self;
        // The text of the chosen line keeps its colour: what is behind follows the selection as far as it can be read.
        let least = READABLE.min(distance(paper, ink));
        let mut soft = (0..=8)
            .rev()
            .map(|step| mixed(paper, self.selection, f64::from(step) / 16.0));
        let lamp_soft = soft.find(|&color| distance(color, ink) >= least);
        let is_dark = light(paper) < light(ink);
        // Two colours that are almost the same would hide what the main button says.
        let on_selection = if distance(self.on_selection, self.selection) >= VISIBLE {
            self.on_selection
        } else if distance(paper, self.selection) > distance(ink, self.selection) {
            paper
        } else {
            ink
        };
        Colors {
            mist: paper,
            surface: paper,
            raised: paper,
            ink,
            ink_soft: ink,
            line: ink,
            line_strong: ink,
            hover: faded(ink, 0.09),
            press: faded(ink, 0.17),
            lamp: self.link,
            lamp_fill: self.selection,
            on_lamp: on_selection,
            lamp_soft: lamp_soft.unwrap_or(paper),
            lamp_strong: self.selection,
            lamp_edge: self.selection,
            danger: ink,
            danger_soft: paper,
            shade: 0,
            key_edge: paper,
            field: faded(ink, 0.09),
            lifted: lamp_soft.unwrap_or(paper),
            inside: paper,
            is_dark,
            weight: if is_dark { DARK.weight } else { LIGHT.weight },
        }
    }
}

/// Red, green and blue, from 0 to 1.
pub fn parts(color: Color) -> [f64; 3] {
    [16, 8, 0].map(|shift| f64::from(color >> shift & 0xff) / 255.0)
}

pub fn mixed(one: Color, other: Color, share: f64) -> Color {
    let (one, other) = (parts(one), parts(other));
    (0..3).fold(0xff, |all, part| {
        let value = one[part] + (other[part] - one[part]) * share;
        all << 8 | (value * 255.0).round() as u32
    })
}

/// How light a colour is for the eye, as the rules of accessibility of the web count it.
fn light(color: Color) -> f64 {
    let [red, green, blue] = parts(color).map(|part| {
        if part <= 0.040_45 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

/// From 1 for the same colour to 21 for black and white, by the same rules.
fn distance(one: Color, other: Color) -> f64 {
    let (one, other) = (light(one), light(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

/// `color` with a part of its strength.
pub fn faded(color: Color, strength: f64) -> Color {
    let alpha = (f64::from(color >> 24) * strength).round() as u32;
    alpha << 24 | color & 0x00ff_ffff
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads `#rrggbb` or `rgb(r g b / a%)`.
    fn color(text: &str) -> Color {
        let text = text.trim();
        if let Some(digits) = text.strip_prefix('#') {
            return 0xff00_0000 | u32::from_str_radix(digits, 16).unwrap();
        }
        let inside = text
            .strip_prefix("rgb(")
            .and_then(|text| text.strip_suffix(')'))
            .unwrap();
        let (parts, alpha) = inside.split_once('/').unwrap();
        let alpha: f64 = alpha.trim().trim_end_matches('%').parse().unwrap();
        let solid = parts
            .split_whitespace()
            .fold(0, |all, part| all << 8 | part.parse::<u32>().unwrap());
        ((alpha * 2.55).round() as u32) << 24 | solid
    }

    #[test]
    fn the_colours_of_the_user_can_always_be_read() {
        assert!((distance(0xff00_0000, 0xffff_ffff) - 21.0).abs() < 0.001);
        // Dark, light, a selection that is as light as the text, and one that is as dark as it.
        for (paper, ink, link, selection, on_selection) in [
            (0x00_0000, 0xff_ffff, 0xff_ff00, 0x1a_ebff, 0x00_0000),
            (0xff_ffff, 0x00_0000, 0x00_009f, 0x37_006e, 0xff_ffff),
            (0x20_2020, 0xff_ffff, 0x75_e9fc, 0x8e_e3f0, 0x26_3b50),
            (0xff_faef, 0x3d_3d3d, 0x1c_5e75, 0x90_3909, 0xff_f5e3),
            (0x00_0000, 0xff_ff00, 0x00_ff00, 0x00_8000, 0xff_ffff),
        ] {
            let solid = |color: u32| 0xff00_0000 | color;
            let contrast = Contrast {
                paper: solid(paper),
                ink: solid(ink),
                link: solid(link),
                selection: solid(selection),
                on_selection: solid(on_selection),
            };
            let colors = Theme::Contrast(contrast).colors();
            for behind in [colors.mist, colors.surface, colors.raised, colors.lamp_soft] {
                for text in [
                    colors.ink,
                    colors.ink_soft,
                    colors.danger,
                    colors.line_strong,
                ] {
                    assert!(distance(text, behind) >= READABLE, "{text:x} on {behind:x}");
                }
            }
            assert_ne!(colors.lamp_soft, colors.surface, "the chosen line is seen");
            assert_eq!(
                (colors.lamp_fill, colors.on_lamp),
                (contrast.selection, contrast.on_selection)
            );
            assert_eq!(colors.is_dark, light(paper) < light(ink));
        }
    }

    #[test]
    fn the_main_button_can_be_read_with_any_selection() {
        let (black, white) = (0xff00_0000, 0xffff_ffff);
        for (selection, on_selection, expected) in [
            (0xff00_0080, white, white),
            (0xff00_0080, 0xff10_1090, white),
            (0xffff_ff00, 0xfff0_f010, black),
        ] {
            let contrast = Contrast {
                paper: black,
                ink: white,
                link: white,
                selection,
                on_selection,
            };
            assert_eq!(Theme::Contrast(contrast).colors().on_lamp, expected);
        }
    }

    #[test]
    fn the_colours_are_those_of_the_style() {
        let css = include_str!("../../ui/css/theme.css");
        for (name, light, dark) in [
            ("mist", LIGHT.mist, DARK.mist),
            ("surface", LIGHT.surface, DARK.surface),
            ("raised", LIGHT.raised, DARK.raised),
            ("ink", LIGHT.ink, DARK.ink),
            ("ink-soft", LIGHT.ink_soft, DARK.ink_soft),
            ("line", LIGHT.line, DARK.line),
            ("line-strong", LIGHT.line_strong, DARK.line_strong),
            ("hover", LIGHT.hover, DARK.hover),
            ("press", LIGHT.press, DARK.press),
            ("lamp", LIGHT.lamp, DARK.lamp),
            ("lamp-fill", LIGHT.lamp_fill, DARK.lamp_fill),
            ("on-lamp", LIGHT.on_lamp, DARK.on_lamp),
            ("lamp-soft", LIGHT.lamp_soft, DARK.lamp_soft),
            ("lamp-strong", LIGHT.lamp_strong, DARK.lamp_strong),
            ("danger", LIGHT.danger, DARK.danger),
            ("danger-soft", LIGHT.danger_soft, DARK.danger_soft),
            ("shade", LIGHT.shade, DARK.shade),
        ] {
            let start = format!("  --{name}: ");
            let line = css.lines().find_map(|line| line.strip_prefix(&start));
            let value = line.unwrap().trim_end_matches(';');
            let pair = value
                .strip_prefix("light-dark(")
                .and_then(|text| text.strip_suffix(')'))
                .and_then(|text| text.split_once(','));
            let (one, two) = pair.unwrap_or((value, value));
            assert_eq!((color(one), color(two)), (light, dark), "{name}");
        }
    }
}
