//! Where each part of a dialog goes. Everything is on whole cells, except the height of the texts.

use super::{Dialog, colors::Font};
#[cfg(windows)]
use super::{View, cards};

/// A narrow screen has a narrower window.
const WIDTH: i32 = 440;
const NARROWEST: i32 = 320;
/// What the highest of the usual pages needs. Below it, the cells become smaller.
const WANTED_HEIGHT: i32 = 313;
pub const MARGIN: i32 = 20;
/// The coast, with the sky over it, which grows when the page has nothing else to show. A short screen takes a part of it.
const SCENE: i32 = 88;
const SMALLEST_SCENE: i32 = 66;
const BUTTON_HEIGHT: i32 = 19;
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
    /// Width and height of the pictures.
    #[cfg(windows)]
    pub picture: (i32, i32),
}

/// Width and height of a text that is cut to stay in a width.
pub type Measure<'a> = &'a dyn Fn(Font, &str, i32) -> (i32, i32);

/// The pixels on a side of a cell, and the cells that the inside of the window can have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub cell: i32,
    pub width: i32,
    pub height: i32,
}

/// For a screen with this scale, and this room for the inside of the window.
pub fn fit(dots_per_inch: i32, (width, height): (i32, i32)) -> Room {
    let wanted = (2 * dots_per_inch + 48) / 96;
    let cell = (2..=wanted)
        .rev()
        .find(|cell| NARROWEST * cell <= width && WANTED_HEIGHT * cell <= height)
        .unwrap_or(2);
    Room {
        cell,
        width: (width / cell).clamp(NARROWEST, WIDTH),
        height: height / cell,
    }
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
    /// `smallest` is the height of the page before, in cells: the window does not become smaller, so that its buttons stay in
    /// place. A dialog that `is_working` shows a bar.
    pub fn new(
        dialog: &Dialog,
        room: Room,
        smallest: i32,
        is_working: bool,
        measure: Measure,
    ) -> Self {
        let cell = room.cell;
        let tallest = room.height * cell;
        #[cfg_attr(not(windows), expect(unused_mut, reason = "only Windows has pictures"))]
        let (mut page, mut wanted) = (
            Self::without_scene(dialog, room, 0, is_working, measure),
            smallest * cell,
        );
        #[cfg(windows)]
        {
            let free = tallest - SMALLEST_SCENE * cell - (page.height - page.picture.1);
            page = match dialog.view {
                View::None => page,
                View::Choices => Self::without_scene(dialog, room, free, is_working, measure),
                View::Rising(_) => Self {
                    picture: cards::rising_size(page.width, cell, room.height),
                    ..page
                },
            };
            if dialog.view != View::None {
                wanted = wanted.max(cards::PAGE_HEIGHT * cell);
            }
        }
        let scene = (wanted - page.height)
            .max(SCENE * cell)
            .min(tallest - page.height)
            .max(SMALLEST_SCENE * cell);
        let rest = (scene + page.height) % cell;
        page.moved_down(scene + (cell - rest) % cell)
    }

    fn moved_down(mut self, scene: i32) -> Self {
        let areas = (self.controls.iter_mut().map(|(_, area)| area))
            .chain(&mut self.card)
            .chain(&mut self.bar);
        for area in areas {
            area.y += scene;
        }
        for (_, y) in &mut self.icons {
            *y += scene;
        }
        self.height += scene;
        self.scene_height = scene;
        self
    }

    /// What is under the coast. `free` is the room for the pictures of the choices, in pixels.
    fn without_scene(
        dialog: &Dialog,
        room: Room,
        free: i32,
        is_working: bool,
        measure: Measure,
    ) -> Self {
        let cell = room.cell;
        let inside = (room.width - 2 * MARGIN) * cell;
        let large = Font::Title { is_large: true };
        let has_large_title = measure(large, &dialog.title, i32::MAX).0 <= inside;
        let mut page = Self {
            width: room.width * cell,
            height: 0,
            scene_height: 0,
            has_large_title,
            controls: Vec::new(),
            card: None,
            icons: Vec::new(),
            bar: None,
            #[cfg(windows)]
            picture: (0, 0),
        };
        let area = |y, height| Area {
            x: MARGIN * cell,
            y,
            width: inside,
            height,
        };
        let mut y = 9 * cell;
        let title = Font::Title {
            is_large: has_large_title,
        };
        for (part, font, text) in [
            (Part::Title, title, &dialog.title),
            (Part::Text, Font::Text, &dialog.text),
        ] {
            let height = measure(font, text, inside).1;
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
        #[cfg(windows)]
        if dialog.view == View::Choices {
            y = page.add_cards(dialog, cell, y, free, measure);
            page.add_buttons(dialog, cell, y + 6 * cell, measure);
            return page;
        }
        #[cfg(not(windows))]
        let _ = free;
        for (index, choice) in dialog.choices.iter().enumerate() {
            let height = choice_height(choice, inside, cell, measure);
            let place = area(y, height).grown(RING * cell);
            page.controls.push((Part::Choice(index), place));
            y += height + 6 * cell;
        }
        page.add_buttons(dialog, cell, y + 6 * cell, measure);
        page
    }

    fn add_facts(&mut self, dialog: &Dialog, cell: i32, top: i32, measure: Measure) -> i32 {
        let (left, gap) = ((MARGIN + 26) * cell, 5 * cell);
        let width = self.width - (MARGIN + 6) * cell - left;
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
            width: self.width - 2 * MARGIN * cell,
            height: bottom - top,
        });
        bottom + 6 * cell
    }

    /// The buttons end at the right, and the box is at their left when there is enough room.
    fn add_buttons(&mut self, dialog: &Dialog, cell: i32, top: i32, measure: Measure) {
        let widths: Vec<_> = dialog
            .buttons
            .iter()
            .map(|text| measure(Font::Strong, text, i32::MAX).0 + 22 * cell)
            .collect();
        let gap = 7 * cell;
        let all: i32 = widths.iter().map(|width| width + gap).sum::<i32>() - gap;
        let mut x = self.width - MARGIN * cell - all;
        let mut y = top;
        if let Some((text, _)) = &dialog.check_box {
            let (width, height) = measure(Font::Text, text, self.width - (2 * MARGIN + 14) * cell);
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
        screens::{Language, Screen},
    };

    const CELL: i32 = 2;
    const ROOM: Room = Room {
        cell: CELL,
        width: WIDTH,
        height: 500,
    };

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
        let page = Page::new(dialog, ROOM, 0, is_working, &measure);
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
        let mut dialog = Screen::Damaged.dialog(Language::English, None);
        let short = check(&dialog, false).height;
        let steady = Page::new(&dialog, ROOM, 250, false, &measure);
        assert_eq!(steady.height, 250 * CELL);
        dialog.text += &r"\folder".repeat(200);
        assert!(check(&dialog, false).height > short + 100);
    }

    #[test]
    fn the_buttons_stay_in_place_from_the_offer_to_the_end() {
        let version = "0.2.0";
        for language in [Language::English, Language::French] {
            let installed = Screen::Installed {
                version,
                is_update: false,
            };
            let mut smallest = 0;
            let places: Vec<_> = [
                (Screen::Install { version }, Some(true), false),
                (Screen::Installing(Step::Files), None, true),
                (installed, None, false),
            ]
            .iter()
            .map(|(screen, has_box, is_working)| {
                let dialog = screen.dialog(language, *has_box);
                check(&dialog, *is_working);
                let page = Page::new(&dialog, ROOM, smallest, *is_working, &measure);
                smallest = page.height / CELL;
                let buttons =
                    (page.controls.iter()).filter(|(part, _)| matches!(part, Part::Button(_)));
                (page.height, buttons.map(|(_, area)| area.y).max())
            })
            .collect();
            assert!(places.iter().all(|place| *place == places[0]), "{places:?}");
        }
    }

    #[test]
    fn the_window_fits_in_the_screen() {
        let size = |dots, room| {
            let room = fit(dots, room);
            (room.cell, room.width)
        };
        assert_eq!(size(96, (2000, 1000)), (2, WIDTH));
        assert_eq!(size(120, (2000, 1000)), (3, WIDTH));
        assert_eq!(size(144, (2000, 1000)), (3, WIDTH));
        assert_eq!(size(192, (2000, 1300)), (4, WIDTH));
        // A screen of 800 by 600, then one of 1080 lines at 200 %, and the same one, upright.
        assert_eq!(size(96, (800, 520)), (2, 400));
        assert_eq!(size(192, (2000, 940)), (3, WIDTH));
        assert_eq!(size(192, (1080, 1800)), (3, 360));
        // The coast takes what is left.
        let version = "0.2.0";
        let dialog = Screen::Install { version }.dialog(Language::French, Some(true));
        let page = Page::new(&dialog, fit(96, (800, 520)), 0, false, &measure);
        assert!(page.height <= 520 && page.scene_height >= SMALLEST_SCENE * CELL);
    }

    #[test]
    fn a_choice_is_named_before_its_colon() {
        assert_eq!(split_choice("Keep"), ("Keep", None));
        let (name, detail) = split_choice("Tout supprimer : é, b");
        assert_eq!((name, detail.as_deref()), ("Tout supprimer", Some("É, b")));
    }
}
