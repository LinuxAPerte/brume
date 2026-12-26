//! Where each part of a dialog goes. Everything is on whole cells, except the height of the texts.

#[cfg(windows)]
use super::cards::StylePart;
use super::{Dialog, colors::Font};

const WIDTH: i32 = 320;
pub const MARGIN: i32 = 20;
const INSIDE: i32 = WIDTH - 2 * MARGIN;
/// The coast, with the sky over it. A short screen takes a part of the sky.
pub const SCENE: i32 = 88;
pub const SMALLEST_SCENE: i32 = 66;
/// The row of the buttons does not move between the dialogs that have a card.
const BUTTONS_AT: i32 = 152;
pub const BUTTON_HEIGHT: i32 = 19;
const BOTTOM: i32 = 13;
/// What the focus takes around a control.
pub const RING: i32 = 2;
pub const BOX_SIDE: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    pub fn grown(self, by: i32) -> Self {
        Self {
            x: self.x - by,
            y: self.y - by,
            width: self.width + 2 * by,
            height: self.height + 2 * by,
        }
    }
}

/// What a control of the window stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Title,
    Text,
    Fact(usize),
    Choice(usize),
    CheckBox,
    Button(usize),
    #[cfg(windows)]
    Style(StylePart),
}

pub struct Page {
    pub width: i32,
    pub height: i32,
    pub scene_height: i32,
    pub has_large_title: bool,
    /// In the order of the Tab key.
    pub controls: Vec<(Part, Area)>,
    pub card: Option<Area>,
    /// Corner of the icon of each fact.
    pub icons: Vec<(i32, i32)>,
    pub bar: Option<Area>,
}

/// Width and height of a text that is cut to stay in a width.
pub type Measure<'a> = &'a dyn Fn(Font, &str, i32) -> (i32, i32);

/// The pixels on a side of a cell and the cells of the coast, for a screen with this scale and this room for
/// the inside of the window.
pub fn fit(dots_per_inch: i32, (width, height): (i32, i32)) -> (i32, i32) {
    const UNDER: i32 = BUTTONS_AT + BUTTON_HEIGHT + BOTTOM;
    let wanted = (2 * dots_per_inch + 48) / 96;
    let cell = (2..=wanted)
        .rev()
        .find(|cell| WIDTH * cell <= width && (SMALLEST_SCENE + UNDER) * cell <= height)
        .unwrap_or(2);
    (cell, (height / cell - UNDER).clamp(SMALLEST_SCENE, SCENE))
}

/// The two parts of a choice: its name, and what comes after the colon.
pub fn split_choice(text: &str) -> (&str, Option<String>) {
    let Some((name, detail)) = text.split_once(':') else {
        return (text, None);
    };
    let mut letters = detail.trim().chars();
    let first = letters
        .next()
        .map(|letter| letter.to_uppercase().to_string());
    (
        name.trim(),
        Some(first.unwrap_or_default() + letters.as_str()),
    )
}

/// The height of a choice of this width.
pub fn choice_height(text: &str, width: i32, cell: i32, measure: Measure) -> i32 {
    let (name, detail) = split_choice(text);
    let width = width - 30 * cell;
    let detail = detail.map_or(0, |detail| measure(Font::Text, &detail, width).1);
    measure(Font::Strong, name, width).1 + detail + 10 * cell
}

impl Page {
    /// `scene` is the height of the coast, and `smallest` the one of the page, in cells. A dialog that
    /// `is_working` shows a bar.
    pub fn new(
        dialog: &Dialog,
        cell: i32,
        (scene, smallest): (i32, i32),
        is_working: bool,
        measure: Measure,
    ) -> Self {
        let has_large_title =
            measure(Font::Title { is_large: true }, &dialog.title, i32::MAX).0 <= INSIDE * cell;
        let mut page = Self {
            width: WIDTH * cell,
            height: 0,
            scene_height: scene * cell,
            has_large_title,
            controls: Vec::new(),
            card: None,
            icons: Vec::new(),
            bar: None,
        };
        let area = |y, height| Area {
            x: MARGIN * cell,
            y,
            width: INSIDE * cell,
            height,
        };
        let mut y = (scene + 9) * cell;
        let title = Font::Title {
            is_large: has_large_title,
        };
        for (part, font, text) in [
            (Part::Title, title, &dialog.title),
            (Part::Text, Font::Text, &dialog.text),
        ] {
            let height = measure(font, text, INSIDE * cell).1;
            page.controls.push((part, area(y, height)));
            y += height + 3 * cell;
        }
        y += 3 * cell;
        if is_working {
            page.bar = Some(area(y, 10 * cell));
            y += 16 * cell;
        }
        if !dialog.facts.is_empty() {
            y = page.add_facts(dialog, cell, y, measure);
        }
        for (index, choice) in dialog.choices.iter().enumerate() {
            let height = choice_height(choice, INSIDE * cell, cell, measure);
            let place = area(y, height).grown(RING * cell);
            page.controls.push((Part::Choice(index), place));
            y += height + 6 * cell;
        }
        let lowest = (smallest - BUTTON_HEIGHT - BOTTOM) * cell;
        page.add_buttons(dialog, cell, lowest.max(y + 6 * cell), measure);
        page
    }

    fn add_facts(&mut self, dialog: &Dialog, cell: i32, top: i32, measure: Measure) -> i32 {
        let (left, gap) = ((MARGIN + 26) * cell, 5 * cell);
        let width = (WIDTH - MARGIN - 6) * cell - left;
        let mut y = top + 7 * cell;
        for (index, fact) in dialog.facts.iter().enumerate() {
            let height = measure(Font::Text, &fact.text, width).1;
            let place = Area {
                x: left,
                y,
                width,
                height,
            };
            self.controls.push((Part::Fact(index), place));
            self.icons.push(((MARGIN + 7) * cell, y - cell));
            y += height + gap;
        }
        let bottom = y - gap + 7 * cell;
        self.card = Some(Area {
            x: MARGIN * cell,
            y: top,
            width: INSIDE * cell,
            height: bottom - top,
        });
        bottom + 6 * cell
    }

    /// The buttons end at the right, and the box is at their left when there is enough room.
    pub fn add_buttons(&mut self, dialog: &Dialog, cell: i32, top: i32, measure: Measure) {
        let widths: Vec<_> = dialog
            .buttons
            .iter()
            .map(|text| measure(Font::Strong, text, i32::MAX).0 + 22 * cell)
            .collect();
        let gap = 7 * cell;
        let all: i32 = widths.iter().map(|width| width + gap).sum::<i32>() - gap;
        let mut x = self.width - MARGIN * cell - all;
        let is_steady = self.card.is_some() || !dialog.choices.is_empty();
        let mut y = if is_steady {
            top.max(self.scene_height + BUTTONS_AT * cell)
        } else {
            top
        };
        if let Some((text, _)) = &dialog.check_box {
            let (width, height) = measure(Font::Text, text, (INSIDE - 14) * cell);
            let place = Area {
                x: MARGIN * cell,
                y: y + (BUTTON_HEIGHT * cell - height) / 2,
                width: width + 16 * cell,
                height,
            };
            if place.x + place.width + gap > x {
                y += height + 8 * cell;
            }
            self.controls
                .push((Part::CheckBox, place.grown(RING * cell)));
        }
        for (index, width) in widths.into_iter().enumerate() {
            let place = Area {
                x,
                y,
                width,
                height: BUTTON_HEIGHT * cell,
            };
            self.controls
                .push((Part::Button(index), place.grown(RING * cell)));
            x += width + gap;
        }
        self.height = y + (BUTTON_HEIGHT + BOTTOM) * cell;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        install::Step,
        platform::dialog::Mood,
        screens::{Language, Screen},
    };

    const CELL: i32 = 2;

    /// Letters of 8 by 20 pixels, which are cut anywhere.
    fn measure(font: Font, text: &str, width: i32) -> (i32, i32) {
        let side = match font {
            Font::Title { is_large: true } => 28,
            Font::Title { .. } => 14,
            _ => 8,
        };
        let lines = text.lines().map(|line| {
            let length = line.chars().count() as i32 * side;
            (length.min(width), (length - 1).max(0) / width + 1)
        });
        lines.fold((0, 0), |all, line| (all.0.max(line.0), all.1 + 20 * line.1))
    }

    fn check(dialog: &Dialog, is_working: bool) -> Page {
        let page = Page::new(dialog, CELL, (SCENE, 0), is_working, &measure);
        let mut bottom = page.scene_height;
        for (part, area) in &page.controls {
            assert!(area.x >= 0 && area.x + area.width <= page.width, "{part:?}");
            assert!(area.y + area.height <= page.height, "{part:?}");
            if !matches!(part, Part::Button(_)) {
                assert!(
                    area.y >= bottom - 2 * RING * CELL,
                    "{part:?} covers another one"
                );
                bottom = area.y + area.height;
            }
        }
        page
    }

    #[test]
    fn a_long_path_makes_the_window_higher() {
        let mut dialog = Dialog {
            mood: Mood::Sad,
            title: "Brume was not installed".into(),
            text: "The disk is full.".into(),
            facts: Vec::new(),
            choices: Vec::new(),
            check_box: None,
            buttons: vec!["Close".into()],
        };
        let short = check(&dialog, false).height;
        let steady = Page::new(&dialog, CELL, (SCENE, 250), false, &measure);
        assert_eq!(steady.height, 250 * CELL);
        dialog.text += &r"\folder".repeat(200);
        assert!(check(&dialog, false).height > short + 100);
    }

    #[test]
    fn the_buttons_stay_in_place_from_the_offer_to_the_end() {
        let folder = std::path::Path::new(r"C:\Users\Zoe\AppData\Local\Programs\Brume");
        let version = "0.2.0";
        for language in [Language::English, Language::French] {
            let places: Vec<_> = [
                (Screen::Install { version, folder }, Some(true), false),
                (Screen::Installing(Step::Files), None, true),
                (Screen::Installed { version }, None, false),
            ]
            .iter()
            .map(|(screen, has_box, is_working)| {
                check(&screen.dialog(language, *has_box), *is_working).height
            })
            .collect();
            assert!(
                places.iter().all(|height| *height == places[0]),
                "{places:?}"
            );
        }
    }

    #[test]
    fn the_window_fits_in_the_screen() {
        assert_eq!(fit(96, (2000, 1000)), (2, SCENE));
        assert_eq!(fit(120, (2000, 1000)), (3, SCENE));
        assert_eq!(fit(144, (2000, 1000)), (3, SCENE));
        assert_eq!(fit(192, (2000, 1200)), (4, SCENE));
        // A screen of 800 by 600, then one of 1080 lines at 200 %.
        let (cell, scene) = fit(96, (2000, 520));
        assert!(cell == 2 && (scene + 184) * cell <= 520);
        assert_eq!(fit(192, (2000, 940)).0, 3);
        // The same one, upright.
        assert_eq!(fit(192, (1080, 1800)).0, 3);
    }

    #[test]
    fn a_choice_is_named_before_its_colon() {
        assert_eq!(split_choice("Keep"), ("Keep", None));
        let (name, detail) = split_choice("Tout supprimer : é, b");
        assert_eq!((name, detail.as_deref()), ("Tout supprimer", Some("É, b")));
    }
}
