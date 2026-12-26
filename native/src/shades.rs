//! The colours of the simple style, from `ui/css/simple`. A test compares them. Brume gives those that come from the colour
//! of the user: see `src/app/shades.rs`.

use serde::{Deserialize, Deserializer, de::Error};

use crate::{
    interface::Interface,
    theme::{Color, Colors, Theme, faded, parts},
};

/// The colour of the user, as it is used on one ground.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Shades {
    #[serde(deserialize_with = "read")]
    text: Color,
    #[serde(deserialize_with = "read")]
    fill: Color,
    #[serde(deserialize_with = "read")]
    strong: Color,
    #[serde(deserialize_with = "read")]
    on: Color,
    #[serde(deserialize_with = "read")]
    soft: Color,
    #[serde(deserialize_with = "read")]
    edge: Color,
}

/// `#rrggbb`.
fn read<'de, D: Deserializer<'de>>(text: D) -> Result<Color, D::Error> {
    let text = String::deserialize(text)?;
    let digits = text.strip_prefix('#').filter(|digits| digits.len() == 6);
    let color = digits.and_then(|digits| Color::from_str_radix(digits, 16).ok());
    Ok(0xff00_0000 | color.ok_or_else(|| D::Error::custom("a colour is `#rrggbb`"))?)
}

struct Ground {
    mist: Color,
    surface: Color,
    raised: Color,
    ink: Color,
    ink_soft: Color,
    line: Color,
    line_strong: Color,
    hover: Color,
    press: Color,
    field: Color,
    lifted: Color,
    inside: Color,
    shade: Color,
}

const LIGHT: Ground = Ground {
    mist: 0xfff3_f4f7,
    surface: 0xffff_ffff,
    raised: 0xfffd_fdfe,
    ink: 0xff1a_1c20,
    ink_soft: 0xff5d_626d,
    line: 0x1714_161c,
    line_strong: 0x2414_161c,
    hover: 0x0f14_161c,
    press: 0x1c14_161c,
    field: 0x0f14_161c,
    lifted: 0xffff_ffff,
    inside: 0xfff6_f7f9,
    shade: 0x2414_1828,
};

const DARK: Ground = Ground {
    mist: 0xff1b_1c20,
    surface: 0xff21_2226,
    raised: 0xff2b_2c31,
    ink: 0xfff3_f4f6,
    ink_soft: 0xffa6_abb6,
    line: 0x17ff_ffff,
    line_strong: 0x24ff_ffff,
    hover: 0x12ff_ffff,
    press: 0x1fff_ffff,
    field: 0x14ff_ffff,
    lifted: 0x1fff_ffff,
    inside: 0xff2a_2b30,
    shade: 0x6100_0000,
};

/// The other colours are the same in both styles. Those that the user chose in the system win.
pub fn colors(theme: Theme, shades: Option<&[Shades; 2]>) -> Colors {
    let usual = theme.colors();
    let (ground, index) = match theme {
        Theme::Light => (LIGHT, 0),
        Theme::Dark => (DARK, 1),
        Theme::Contrast(_) => return usual,
    };
    let colors = Colors {
        mist: ground.mist,
        surface: ground.surface,
        raised: ground.raised,
        ink: ground.ink,
        ink_soft: ground.ink_soft,
        line: ground.line,
        line_strong: ground.line_strong,
        hover: ground.hover,
        press: ground.press,
        shade: ground.shade,
        key_edge: ground.line,
        field: ground.field,
        lifted: ground.lifted,
        inside: ground.inside,
        weight: 400,
        ..usual
    };
    let Some(shades) = shades.map(|shades| shades[index]) else {
        return colors;
    };
    Colors {
        lamp: shades.text,
        lamp_fill: shades.fill,
        on_lamp: shades.on,
        lamp_soft: shades.soft,
        lamp_strong: shades.strong,
        lamp_edge: shades.edge,
        ..colors
    }
}

impl Interface {
    pub(crate) fn colors(&self) -> Colors {
        let settings = &self.state.settings;
        if settings.is_simple() {
            colors(self.theme, settings.shades.as_ref())
        } else {
            self.theme.colors()
        }
    }
}

/// Of the groups of tabs, by their number.
const GROUPS: [Color; 4] = [0xff1f_a971, 0xff4c_7dff, 0xffb6_5cf0, 0xfff0_8a24];

/// The colour of a group: its line, what is behind its name, and its name.
pub fn group(colors: &Colors, number: usize) -> [Color; 3] {
    let line = GROUPS[number % GROUPS.len()];
    let (behind, toward, share) = if colors.is_dark {
        (0.3, 1.0, 0.48)
    } else {
        (0.2, 0.0, 0.38)
    };
    [line, faded(line, behind), seen_mix(line, toward, share)]
}

/// Behind the icons of a folded group, in a narrow column.
pub fn group_tile(number: usize) -> Color {
    faded(GROUPS[number % GROUPS.len()], 0.26)
}

/// A colour mixed with black (0) or white (1), as the eye sees it: `color-mix(in oklab, …)` of CSS.
fn seen_mix(color: Color, other: f64, share: f64) -> Color {
    let [red, green, blue] = parts(color).map(|part| {
        if part <= 0.040_45 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    });
    let rest = 1.0 - share;
    // Black and white have no hue: each of the three parts of the eye goes towards the same number.
    let part = |red_share: f64, green_share: f64, blue_share: f64| {
        let seen = (red_share * red + green_share * green + blue_share * blue).cbrt();
        (seen * rest + other * share).powi(3)
    };
    let long = part(0.412_221_470_8, 0.536_332_536_3, 0.051_445_992_9);
    let middle = part(0.211_903_498_2, 0.680_699_545_1, 0.107_396_956_6);
    let short = part(0.088_302_461_9, 0.281_718_837_6, 0.629_978_700_5);
    let mixed = [
        4.076_741_662_1 * long - 3.307_711_591_3 * middle + 0.230_969_929_2 * short,
        -1.268_438_004_6 * long + 2.609_757_401_1 * middle - 0.341_319_396_5 * short,
        -0.004_196_086_3 * long - 0.703_418_614_7 * middle + 1.707_614_701 * short,
    ];
    mixed.iter().fold(0xff, |all, &part| {
        let part = part.clamp(0.0, 1.0);
        let part = if part <= 0.003_130_8 {
            part * 12.92
        } else {
            1.055 * part.powf(1.0 / 2.4) - 0.055
        };
        all << 8 | (part * 255.0).round() as Color
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads `#rrggbb`, `rgb(r g b)` or `rgb(r g b / a%)`.
    fn color(text: &str) -> Color {
        let text = text.trim();
        if let Some(digits) = text.strip_prefix('#') {
            return 0xff00_0000 | Color::from_str_radix(digits, 16).unwrap();
        }
        let inside = text.strip_prefix("rgb(").unwrap().trim_end_matches(')');
        let (solid, alpha) = inside.split_once('/').unwrap_or((inside, "100%"));
        let alpha: f64 = alpha.trim().trim_end_matches('%').parse().unwrap();
        let solid = solid
            .split_whitespace()
            .fold(0, |all, part| all << 8 | part.parse::<Color>().unwrap());
        ((alpha * 2.55).round() as Color) << 24 | solid
    }

    #[test]
    fn the_colours_are_those_of_the_simple_style() {
        let css = include_str!("../../ui/css/simple/theme.css");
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
            ("field", LIGHT.field, DARK.field),
            ("lifted", LIGHT.lifted, DARK.lifted),
            ("inside", LIGHT.inside, DARK.inside),
            ("shade", LIGHT.shade, DARK.shade),
        ] {
            let start = format!("  --{name}: light-dark(");
            let line = css.lines().find_map(|line| line.strip_prefix(&start));
            let (one, two) = line.unwrap().split_once(", ").unwrap();
            let two = two.strip_suffix(");").unwrap();
            assert_eq!((color(one), color(two)), (light, dark), "{name}");
        }
        assert!(css.contains("--weight: 400;"));
    }

    #[test]
    fn the_groups_have_the_colours_of_the_page() {
        let css = include_str!("../../ui/css/shared/column.css");
        for (number, group) in GROUPS.iter().enumerate() {
            let start = format!("[data-colour=\"{number}\"] {{");
            let (_, rest) = css.split_once(&start).unwrap();
            let value = rest.trim_start().strip_prefix("--group: ").unwrap();
            assert_eq!(color(value.split_once(';').unwrap().0), *group);
        }
        for share in ["#000 38%", "#fff 48%"] {
            assert!(css.contains(&format!("color-mix(in oklab, var(--group), {share})")));
        }
        assert_eq!(seen_mix(0xff80_8080, 0.0, 0.0), 0xff80_8080);
        assert_eq!(seen_mix(0xff80_8080, 1.0, 1.0), 0xffff_ffff);
    }

    #[test]
    fn the_colour_of_the_user_is_read() {
        let shade = |color: &str| {
            serde_json::json!({
                "text": color, "fill": color, "strong": color, "on": color, "soft": color, "edge": color,
            })
        };
        let both = serde_json::json!([shade("#102030"), shade("#aabbcc")]);
        let both: [Shades; 2] = serde_json::from_value(both).unwrap();
        assert_eq!(colors(Theme::Light, Some(&both)).lamp, 0xff10_2030);
        assert_eq!(colors(Theme::Dark, Some(&both)).lamp_fill, 0xffaa_bbcc);
        for wrong in ["red", "#12", "#gggggg"] {
            assert!(serde_json::from_value::<Shades>(shade(wrong)).is_err());
        }
    }
}
