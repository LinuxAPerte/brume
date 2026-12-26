//! Where each part of the page of the styles goes. It is wider than the other pages, and its pictures take the room that is
//! left: a small screen shows smaller ones.

use super::{
    Dialog,
    cards::{Cards, StylePart},
    colors::Font,
    page::{
        Area, BUTTON_HEIGHT, MARGIN, Measure, Page, Part, RING, SCENE, SMALLEST_SCENE,
        choice_height,
    },
    pictures,
};
use crate::styles::Style;

const WIDTH: i32 = 440;
/// Between both styles.
const GAP: i32 = 12;
/// The room that shows the pictures well. Below it, the cells become smaller.
const WANTED_HEIGHT: i32 = 290;
const SMALLEST_PICTURE: i32 = 60;

/// The pixels on a side of a cell, for a screen with this scale and this room for the inside of the window.
pub fn fit(dots_per_inch: i32, (width, height): (i32, i32)) -> i32 {
    let wanted = (2 * dots_per_inch + 48) / 96;
    (2..=wanted)
        .rev()
        .find(|cell| WIDTH * cell <= width && WANTED_HEIGHT * cell <= height)
        .unwrap_or(2)
}

/// `room` is the largest size of the inside of the window.
pub fn lay_out(
    dialog: &Dialog,
    cards: &Cards,
    cell: i32,
    room: (i32, i32),
    measure: Measure,
) -> Page {
    let around = (2 * MARGIN + GAP) * cell;
    let widest = if cards.is_large {
        room.0
    } else {
        room.0.min(WIDTH * cell)
    };
    let place = |width, scene, picture| {
        let page = Page {
            width,
            height: 0,
            scene_height: scene * cell,
            has_large_title: false,
            controls: Vec::new(),
            card: None,
            icons: Vec::new(),
            bar: None,
        };
        page.with_cards(dialog, cards, cell, picture, measure)
    };
    let rest = place(widest, 0, (0, 0)).height;
    let (file_width, file_height) = pictures::size();
    let picture_width = ((room.1 - rest) * file_width / file_height)
        .max(SMALLEST_PICTURE * cell)
        .min((widest - around) / 2)
        .min(file_width);
    let picture = (picture_width, picture_width * file_height / file_width);
    if cards.is_large {
        // A wide screen has more room at the sides than the pictures can take.
        let width = (2 * picture_width + around).max(widest.min(WIDTH * cell));
        return place(width, 0, picture);
    }
    let sky = (room.1 - rest - picture.1) / cell;
    let scene = if sky < SMALLEST_SCENE {
        0
    } else {
        sky.min(SCENE)
    };
    place(widest, scene, picture)
}

impl Page {
    fn with_cards(
        mut self,
        dialog: &Dialog,
        cards: &Cards,
        cell: i32,
        picture: (i32, i32),
        measure: Measure,
    ) -> Self {
        let left = MARGIN * cell;
        let inside = self.width - 2 * left;
        let column = (inside - GAP * cell) / 2;
        let button_height = BUTTON_HEIGHT * cell;
        // What can have the focus is larger than what it shows.
        let used = |part, x, y, width, height| {
            let place = Area {
                x,
                y,
                width,
                height,
            };
            (Part::Style(part), place.grown(RING * cell))
        };
        let text = |part, y, width, height| {
            let place = Area {
                x: left,
                y,
                width,
                height,
            };
            (part, place)
        };

        let mut y = self.scene_height + 9 * cell;
        let large = Font::Title { is_large: true };
        self.has_large_title = measure(large, &dialog.title, i32::MAX).0 <= inside;
        let title = Font::Title {
            is_large: self.has_large_title,
        };
        let height = measure(title, &dialog.title, inside).1;
        self.controls.push(text(Part::Title, y, inside, height));
        y += height + 3 * cell;

        let shades = (cards.words.shades).map(|words| measure(Font::Strong, words, i32::MAX).0);
        let shade = shades[0].max(shades[1]) + 22 * cell;
        let width = inside - shade - GAP * cell;
        let height = measure(Font::Text, &dialog.text, width).1;
        let row = height.max(button_height);
        if !dialog.text.is_empty() {
            let part = text(Part::Text, y + (row - height) / 2, width, height);
            self.controls.push(part);
        }
        let x = left + inside - shade;
        let place = used(StylePart::Shade, x, y, shade, button_height);
        self.controls.push(place);
        y += row + 7 * cell;

        let heights = (cards.words.labels).map(|label| choice_height(label, column, cell, measure));
        let label = heights[0].max(heights[1]);
        let can_try = cards.can_try && !cards.is_large;
        let mut bottom = y;
        for (index, style) in Style::ALL.into_iter().enumerate() {
            let x = left + index as i32 * (column + GAP * cell);
            let middle = x + (column - picture.0) / 2;
            let place = used(StylePart::Picture(style), middle, y, picture.0, picture.1);
            self.controls.push(place);
            bottom = y + picture.1 + 5 * cell;
            let place = used(StylePart::Tick(style), x, bottom, column, label);
            self.controls.push(place);
            bottom += label + 6 * cell;
            if can_try {
                let place = used(StylePart::Try(style), x, bottom, column, button_height);
                self.controls.push(place);
                bottom += button_height + 6 * cell;
            }
        }
        if !cards.is_large {
            let heights = (cards.words.hints).map(|hint| measure(Font::Text, hint, inside).1);
            let height = heights.into_iter().max().unwrap_or_default();
            let part = Part::Style(StylePart::Hint);
            self.controls.push(text(part, bottom, inside, height));
            bottom += height + 6 * cell;
        }
        self.add_buttons(dialog, cell, bottom, measure);
        self
    }
}
