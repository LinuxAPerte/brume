//! The colours that come from the one of the user: here those of the simple style, and in `cells` those of the other one.
//! What is written with them can always be read.

pub(super) mod cells;

use serde::Serialize;

/// As `#rrggbb`.
type Colour = String;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub(super) struct Shades {
    text: Colour,
    fill: Colour,
    strong: Colour,
    /// What is written on `fill`.
    on: Colour,
    soft: Colour,
    edge: Colour,
}

/// What is behind the colours. The same values are in the `theme.css` of each style.
struct Ground {
    is_light: bool,
    ink: &'static str,
    /// What is written on a strong colour, in the light.
    paper: &'static str,
    behind: [&'static str; 3],
    /// Lightness and strength of the faint shade.
    soft: (f64, f64),
}

const LIGHT: Ground = Ground {
    is_light: true,
    ink: "#16181d",
    paper: "#ffffff",
    behind: ["#f1f2f5", "#fafafb", "#ffffff"],
    soft: (0.935, 0.045),
};
const DARK: Ground = Ground {
    is_light: false,
    ink: "#14161a",
    paper: "#ffffff",
    behind: ["#11141d", "#1d212c", "#292d39"],
    soft: (0.35, 0.055),
};

/// Contrast that the rules for readable texts ask for.
const READABLE: f64 = 4.5;

/// A colour as the eye sees it (OKLCH).
#[derive(Clone, Copy)]
struct Seen {
    light: f64,
    strength: f64,
    hue: f64,
}

fn linear(colour: &str) -> [f64; 3] {
    [1, 3, 5].map(|at| {
        let part = colour.get(at..at + 2).unwrap_or_default();
        let part = f64::from(u8::from_str_radix(part, 16).unwrap_or_default()) / 255.0;
        if part <= 0.04045 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// From 1 to 21.
fn contrast(one: &str, other: &str) -> f64 {
    let brightness = |colour| {
        let [red, green, blue] = linear(colour);
        0.2126 * red + 0.7152 * green + 0.0722 * blue + 0.05
    };
    let (one, other) = (brightness(one), brightness(other));
    one.max(other) / one.min(other)
}

impl Seen {
    fn of(colour: &str) -> Self {
        let [red, green, blue] = linear(colour);
        let long = (0.4122214708 * red + 0.5363325363 * green + 0.0514459929 * blue).cbrt();
        let middle = (0.2119034982 * red + 0.6806995451 * green + 0.1073969566 * blue).cbrt();
        let short = (0.0883024619 * red + 0.2817188376 * green + 0.6299787005 * blue).cbrt();
        let a = 1.9779984951 * long - 2.428592205 * middle + 0.4505937099 * short;
        let b = 0.0259040371 * long + 0.7827717662 * middle - 0.808675766 * short;
        Self {
            light: 0.2104542553 * long + 0.793617785 * middle - 0.0040720468 * short,
            strength: a.hypot(b),
            hue: b.atan2(a),
        }
    }

    fn lighter(self, by: f64) -> Self {
        Self {
            light: self.light + by,
            ..self
        }
    }

    /// The same colour on a screen, less strong if the screen cannot show it.
    fn shown(self) -> Colour {
        let mut left = self.strength;
        loop {
            let (a, b) = (
                left.max(0.0) * self.hue.cos(),
                left.max(0.0) * self.hue.sin(),
            );
            let long = (self.light + 0.3963377774 * a + 0.2158037573 * b).powi(3);
            let middle = (self.light - 0.1055613458 * a - 0.0638541728 * b).powi(3);
            let short = (self.light - 0.0894841775 * a - 1.291485548 * b).powi(3);
            let parts = [
                4.0767416621 * long - 3.3077115913 * middle + 0.2309699292 * short,
                -1.2684380046 * long + 2.6097574011 * middle - 0.3413193965 * short,
                -0.0041960863 * long - 0.7034186147 * middle + 1.707614701 * short,
            ];
            if left <= 0.0 || parts.iter().all(|part| (-0.0005..1.0005).contains(part)) {
                let [red, green, blue] = parts.map(on_screen);
                return format!("#{red:02x}{green:02x}{blue:02x}");
            }
            left -= 0.004;
        }
    }
}

fn on_screen(part: f64) -> u8 {
    let part = part.clamp(0.0, 1.0);
    let part = if part <= 0.0031308 {
        part * 12.92
    } else {
        1.055 * part.powf(1.0 / 2.4) - 0.055
    };
    (255.0 * part).round() as u8
}

/// Makes a colour darker or lighter, only as much as it takes to be read.
fn readable(colour: &str, behind: &[&str], step: f64) -> Colour {
    let mut seen = Seen::of(colour);
    let mut result = colour.to_owned();
    for _ in 0..101 {
        if behind
            .iter()
            .all(|behind| contrast(&result, behind) >= READABLE)
        {
            break;
        }
        seen.light = (seen.light + step).clamp(0.0, 1.0);
        result = seen.shown();
    }
    result
}

/// The shades of `accent`, in the light and in the dark.
pub(super) fn shades(accent: &str) -> [Shades; 2] {
    [LIGHT, DARK].map(|ground| shades_on(accent, &ground))
}

fn shades_on(accent: &str, ground: &Ground) -> Shades {
    let seen = Seen::of(accent);
    let (light, strongest) = ground.soft;
    let soft = Seen {
        light,
        strength: seen.strength.min(strongest),
        ..seen
    }
    .shown();
    let [first, second, third] = ground.behind;
    let step = if ground.is_light { -0.01 } else { 0.01 };
    let text = readable(accent, &[first, second, third, &soft], step);
    // In the dark, a light surface with a dark text is easier on the eyes.
    if !ground.is_light {
        return Shades {
            strong: Seen::of(&text).lighter(0.06).shown(),
            on: ground.ink.into(),
            fill: text.clone(),
            edge: text.clone(),
            soft,
            text,
        };
    }
    let is_for_paper = contrast(accent, ground.paper) >= 3.2;
    let fill = if is_for_paper {
        readable(accent, &[ground.paper], step)
    } else {
        accent.to_owned()
    };
    let strong = Seen::of(&fill).lighter(if is_for_paper { -0.06 } else { 0.05 });
    // A pale colour keeps its own look, with an edge that can be seen.
    let has_edge = contrast(&fill, first) >= 3.0;
    Shades {
        strong: strong.shown(),
        on: if is_for_paper {
            ground.paper
        } else {
            ground.ink
        }
        .into(),
        edge: if has_edge { &fill } else { &text }.clone(),
        soft,
        fill,
        text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made by the page that fixed the colours of the design, each one in the light then in the dark: text, fill, strong,
    /// on, soft and edge.
    const EXPECTED: [(&str, &str); 34] = [
        ("#1f3df0", "#1f3df0 #1f3df0 #1621db #ffffff #e1eafe #1f3df0"),
        ("#1f3df0", "#7ea3fd #7ea3fd #9ab8fe #14161a #2d3a57 #7ea3fd"),
        ("#0b7fd6", "#006ab6 #0579cd #0267b1 #ffffff #dbecfd #0579cd"),
        ("#0b7fd6", "#57acfd #57acfd #80bfff #14161a #233d56 #57acfd"),
        ("#00857f", "#0f746f #00857f #07716c #ffffff #c8f4f0 #00857f"),
        ("#00857f", "#4fb7b0 #4fb7b0 #64cac3 #14161a #0c4440 #4fb7b0"),
        ("#1b8a3f", "#017a32 #15873c #077330 #ffffff #d6f2d9 #15873c"),
        ("#1b8a3f", "#54b96b #54b96b #68cc7d #14161a #25422a #54b96b"),
        ("#f2b705", "#856304 #f2b705 #fec94c #16181d #f7e8c8 #856304"),
        ("#f2b705", "#f2b705 #f2b705 #fecd60 #14161a #483815 #f2b705"),
        ("#f2701d", "#ac4b04 #f2701d #ff8441 #16181d #fde3d7 #ac4b04"),
        ("#f2701d", "#ff7e34 #ff7e34 #ff9f70 #14161a #523121 #ff7e34"),
        ("#e0357f", "#c7116b #d92d79 #c30968 #ffffff #fee1e9 #d92d79"),
        ("#e0357f", "#fe78a7 #fe78a7 #fe9cbb #14161a #522e39 #fe78a7"),
        ("#7a3ff2", "#7a3ff2 #7a3ff2 #6a25dd #ffffff #e9e6ff #7a3ff2"),
        ("#7a3ff2", "#a994fe #a994fe #bbadfe #14161a #3b3555 #a994fe"),
        ("#5c6370", "#5c6370 #5c6370 #4c525f #ffffff #e2eaf9 #5c6370"),
        ("#5c6370", "#9da4b3 #9da4b3 #b0b7c6 #14161a #343b47 #9da4b3"),
        ("#000000", "#000000 #000000 #000000 #ffffff #e9e9e9 #000000"),
        ("#000000", "#a4a4a4 #a4a4a4 #b7b7b7 #14161a #3a3a3a #a4a4a4"),
        ("#ffffff", "#696969 #ffffff #ffffff #16181d #e9e9e9 #696969"),
        ("#ffffff", "#ffffff #ffffff #ffffff #14161a #3a3a3a #ffffff"),
        ("#ff0000", "#cf0905 #ea0000 #ca0905 #ffffff #ffe2dd #ea0000"),
        ("#ff0000", "#fe7f6e #fe7f6e #fea192 #14161a #542f2a #fe7f6e"),
        ("#00ff00", "#037b03 #00ff00 #a0ff99 #16181d #d9f2d6 #037b03"),
        ("#00ff00", "#00ff00 #00ff00 #afffa8 #14161a #294227 #00ff00"),
        ("#0000ff", "#0000ff #0000ff #0004d2 #ffffff #e0eafe #0000ff"),
        ("#0000ff", "#78a2fe #78a2fe #95b7ff #14161a #2c3a57 #78a2fe"),
        ("#808080", "#696969 #747474 #636363 #ffffff #e9e9e9 #747474"),
        ("#808080", "#a4a4a4 #a4a4a4 #b7b7b7 #14161a #3a3a3a #a4a4a4"),
        ("#ffe4b5", "#7d653a #ffe4b5 #fef8ed #16181d #f9e7c8 #7d653a"),
        ("#ffe4b5", "#ffe4b5 #ffe4b5 #fefbf6 #14161a #493716 #ffe4b5"),
        ("#123456", "#123456 #123456 #022445 #ffffff #dcebfd #123456"),
        ("#123456", "#83a8d1 #83a8d1 #95bbe5 #14161a #243c56 #83a8d1"),
    ];

    #[test]
    fn same_colours_as_the_design() {
        for (index, (accent, expected)) in EXPECTED.into_iter().enumerate() {
            let Shades {
                text,
                fill,
                strong,
                on,
                soft,
                edge,
            } = &shades(accent)[index % 2];
            let found = [text, fill, strong, on, soft, edge].map(String::as_str);
            assert_eq!(found.join(" "), expected, "{accent}");
        }
    }

    #[test]
    fn everything_can_be_read() {
        for number in (0..0x100_0000).step_by(0x02_0F1D) {
            let accent = format!("#{number:06x}");
            for (shades, ground) in shades(&accent).iter().zip([LIGHT, DARK]) {
                let mut pairs = vec![
                    (&shades.on, shades.fill.as_str()),
                    (&shades.text, &shades.soft),
                ];
                pairs.extend(ground.behind.map(|behind| (&shades.text, behind)));
                for (text, behind) in pairs {
                    let contrast = contrast(text, behind);
                    assert!(
                        contrast >= READABLE,
                        "{accent}: {text} on {behind}, {contrast}"
                    );
                }
            }
        }
    }
}
