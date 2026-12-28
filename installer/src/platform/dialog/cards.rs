//! The real pictures of Brume: one on the card of each style, and the one that comes out of the hills.

use super::{
    Dialog, View,
    canvas::Canvas,
    look::Look,
    motion::Motion,
    page::{Area, MARGIN, Measure, Page, Part, RING, choice_height},
    paint::{self, State},
    pictures::{self, Pictures},
};
use crate::styles::Style;

/// Cells of all the pages with pictures, on a screen that is high enough.
pub const PAGE_HEIGHT: i32 = 336;
/// Cells between both cards.
const GAP: i32 = 12;
const SMALLEST_PICTURE: i32 = 40;
/// Cells between the shore and the picture that is out of the hills, then over this picture, then under the coast.
const UNDER_PICTURE: i32 = 20;
const OVER_PICTURE: i32 = 18;
const UNDER_COAST: i32 = 118;
/// The mist hides the picture little by little, between these heights over the shore, in cells.
const MIST: (i32, i32) = (56, 24);
/// Parts of the veil on a card that is not chosen, out of 255.
const VEIL: u32 = 110;

/// Width and height of a picture that has this width at most, and this height.
fn fitted(width: i32, height: i32) -> (i32, i32) {
    let (file_width, file_height) = pictures::size();
    let width = width.min(height * file_width / file_height);
    (width, width * file_height / file_width)
}

/// Size of the picture in a window of this width in pixels, and of this height at most in cells: the same one on every page.
pub fn rising_size(page_width: i32, cell: i32, tallest: i32) -> (i32, i32) {
    let coast = tallest.min(PAGE_HEIGHT) - UNDER_COAST;
    let height = (coast - UNDER_PICTURE - OVER_PICTURE) * cell;
    fitted(page_width * 5 / 9, height)
}

/// Draws the picture of the page, that the mist hides under the hills. The pixels of the mist are cells.
pub fn draw_rising(
    canvas: &mut Canvas,
    look: &Look,
    (view, page): (View, &Page),
    pictures: &Pictures,
    motion: &Motion,
) {
    /// How much mist takes each of the 4 by 4 cells, out of 16.
    const GRAIN: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    let (cell, palette) = (look.cell, &look.palette);
    let View::Rising(style) = view else {
        return;
    };
    let Some(picture) = pictures.get(style, palette.is_dark, page.picture) else {
        return;
    };
    let ((width, height), shore) = (page.picture, motion.shore());
    let way = (height + UNDER_PICTURE * cell) as f32;
    let area = Area {
        x: page.width - MARGIN * cell - width,
        y: shore - (way * motion.rise()) as i32,
        width,
        height,
    };
    canvas.fill(area.grown(cell), palette.line_strong);
    canvas.picture(area, &picture, (palette.surface, 0));
    let (start, end) = (shore - MIST.0 * cell, shore - MIST.1 * cell);
    let columns = area.width / cell + 3;
    for line in 0..MIST.0 {
        let y = start + line * cell;
        let mist = 16 * (y - start) / (end - start);
        for column in 0..columns {
            let is_hidden = GRAIN[line as usize % 4][column as usize % 4] < mist;
            if is_hidden && y >= area.y - cell {
                let place = Area {
                    x: area.x + (column - 1) * cell,
                    y,
                    width: cell,
                    height: cell,
                };
                canvas.fill(place, palette.surface);
            }
        }
    }
}

impl Page {
    /// Gives the end of the cards. `free` is the room for the pictures, in pixels.
    pub fn add_cards(
        &mut self,
        dialog: &Dialog,
        cell: i32,
        top: i32,
        free: i32,
        measure: Measure,
    ) -> i32 {
        let width = (self.width - (2 * MARGIN + GAP) * cell) / 2;
        let labels = (dialog.choices.iter()).map(|text| choice_height(text, width, cell, measure));
        let label = labels.max().unwrap_or_default();
        self.picture = fitted(width - 2 * cell, free.max(SMALLEST_PICTURE * cell));
        let height = cell + self.picture.1 + label;
        for index in 0..dialog.choices.len() {
            let place = Area {
                x: MARGIN * cell + index as i32 * (width + GAP * cell),
                y: top,
                width,
                height,
            };
            self.controls
                .push((Part::Choice(index), place.grown(RING * cell)));
        }
        top + height
    }
}

/// Draws a control in a canvas of its size. A choice with a picture is a card.
pub fn draw_control(
    canvas: &mut Canvas,
    look: &Look,
    (dialog, page): (&Dialog, &Page),
    pictures: &Pictures,
    part: Part,
    all: Area,
    state: State,
) {
    match (part, dialog.view) {
        (Part::Choice(index), View::Choices) => {
            let picture = pictures.get(Style::ALL[index], look.palette.is_dark, page.picture);
            let picture = (page.picture, picture.as_deref());
            draw_card(canvas, look, &dialog.choices[index], picture, all, state);
        }
        _ => paint::control(canvas, look, dialog, part, all, state),
    }
}

/// The picture, then the words.
fn draw_card(
    canvas: &mut Canvas,
    look: &Look,
    text: &str,
    ((width, height), picture): ((i32, i32), Option<&[u32]>),
    all: Area,
    state: State,
) {
    let (cell, palette) = (look.cell, &look.palette);
    let area = paint::background(canvas, look, all, state);
    let (fill, border) = paint::choice_colors(palette, state);
    canvas.card(area, cell, fill, border);
    let place = Area {
        x: area.x + (area.width - width) / 2,
        y: area.y + cell,
        width,
        height,
    };
    if let Some(picture) = picture {
        let veil = VEIL * (255 - state.checked) / 255 * (255 - state.light / 2) / 255;
        canvas.picture(place, picture, (palette.surface, veil));
    }
    let words = Area {
        y: place.y + height,
        height: area.height - cell - height,
        ..area
    };
    let line = Area {
        height: cell,
        ..words
    };
    canvas.fill(line, border);
    paint::choice(canvas, look, text, words, state.checked);
}
