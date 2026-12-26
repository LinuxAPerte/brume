//! The shades of the style in cells, whose buttons have a thick edge at the bottom.

use serde::Serialize;

use super::{Colour, Ground, Seen, shades_on};
use crate::storage::settings::ACCENT;

#[derive(Debug, PartialEq, Serialize)]
pub(in crate::app) struct Shades {
    #[serde(flatten)]
    usual: super::Shades,
    /// The bottom of a button, darker than its `fill`.
    deep: Colour,
}

const LIGHT: Ground = Ground {
    is_light: true,
    ink: "#0a0b12",
    paper: "#fafbfd",
    behind: ["#dce4f7", "#eaeffa", "#fafbfd"],
    soft: (0.896, 0.05),
};
const DARK: Ground = Ground {
    is_light: false,
    ink: "#080a1c",
    paper: "#fafbfd",
    behind: ["#10152e", "#0a0e22", "#1a2144"],
    soft: (0.32, 0.1),
};
/// Least lightness of a colour in the dark, where it shines.
const LIT: f64 = 0.77;

/// The blue of Brume was drawn by hand, in the light then in the dark: text, fill, strong, on, soft, edge and deep.
const BLUE: [[&str; 7]; 2] = [
    [
        "#1f3df0", "#1f3df0", "#1730c4", "#f4f4f0", "#cfdcff", "#1f3df0", "#142aa8",
    ],
    [
        "#7fb0ff", "#7fb0ff", "#a9caff", "#080a1c", "#1b2a6b", "#7fb0ff", "#4676d8",
    ],
];

/// The shades of `accent`, in the light and in the dark.
pub(in crate::app) fn shades(accent: &str) -> [Shades; 2] {
    if accent.eq_ignore_ascii_case(ACCENT) {
        return BLUE.map(|colours| {
            let [text, fill, strong, on, soft, edge, deep] = colours.map(Colour::from);
            let usual = super::Shades {
                text,
                fill,
                strong,
                on,
                soft,
                edge,
            };
            Shades { usual, deep }
        });
    }
    let seen = Seen::of(accent);
    let lit = Seen {
        light: seen.light.max(LIT),
        ..seen
    };
    [(accent, LIGHT, 0.13), (&lit.shown(), DARK, 0.17)].map(|(colour, ground, depth)| {
        let usual = shades_on(colour, &ground);
        let deep = Seen::of(&usual.fill).lighter(-depth).shown();
        Shades { usual, deep }
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        super::{READABLE, contrast},
        *,
    };

    /// Those that the interface offers.
    const OFFERED: [&str; 9] = [
        "#1f3df0", "#0b7fd6", "#00857f", "#1b8a3f", "#f2b705", "#f2701d", "#e0357f", "#7a3ff2",
        "#5c6370",
    ];

    #[test]
    fn the_blue_of_brume_is_the_one_that_was_drawn() {
        let drawn = json!([
            {
                "text": "#1f3df0", "fill": "#1f3df0", "strong": "#1730c4", "on": "#f4f4f0",
                "soft": "#cfdcff", "edge": "#1f3df0", "deep": "#142aa8",
            },
            {
                "text": "#7fb0ff", "fill": "#7fb0ff", "strong": "#a9caff", "on": "#080a1c",
                "soft": "#1b2a6b", "edge": "#7fb0ff", "deep": "#4676d8",
            },
        ]);
        assert_eq!(json!(shades("#1f3df0")), drawn);
        assert_eq!(json!(shades("#1F3DF0")), drawn);
    }

    #[test]
    fn a_pink_looks_like_the_one_that_was_drawn() {
        let [light, dark] = shades("#e0357f");
        for (found, drawn) in [
            (&light.usual.fill, "#e0357f"),
            (&light.deep, "#a11b56"),
            (&dark.usual.fill, "#ff8fb8"),
            (&dark.deep, "#d05184"),
            (&dark.usual.soft, "#54203a"),
        ] {
            let (one, other) = (Seen::of(found), Seen::of(drawn));
            assert!((one.light - other.light).abs() < 0.04, "{found} {drawn}");
            assert!(
                (one.strength - other.strength).abs() < 0.04,
                "{found} {drawn}"
            );
        }
    }

    #[test]
    fn everything_can_be_read() {
        let free = (0..0x100_0000).step_by(0x02_0F1D);
        let free = free.map(|number| format!("#{number:06x}"));
        let extreme = ["#ffffff", "#000000", "#ffff00", "#808080"];
        let known = OFFERED.into_iter().chain(extreme).map(str::to_owned);
        for accent in known.chain(free) {
            for (Shades { usual, deep }, ground) in shades(&accent).iter().zip([LIGHT, DARK]) {
                let mut pairs = vec![
                    (&usual.on, usual.fill.as_str()),
                    (&usual.on, &usual.strong),
                    (&usual.text, &usual.soft),
                ];
                pairs.extend(ground.behind.map(|behind| (&usual.text, behind)));
                for (text, behind) in pairs {
                    let contrast = contrast(text, behind);
                    assert!(
                        contrast >= READABLE,
                        "{accent}: {text} on {behind}, {contrast}"
                    );
                }
                let is_darker = Seen::of(deep).light < Seen::of(&usual.fill).light;
                assert!(is_darker || usual.fill == "#000000", "{accent}: {deep}");
            }
        }
    }
}
