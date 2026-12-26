//! What the window shows: the hills, the stroke, and the controls in the colours of Brume.

use std::time::Instant;

use super::{
    Dialog, Mood,
    art::{self, Drawing},
    canvas::{CENTERED, Canvas, WRAPPED},
    colors::{Color, Font, mix},
    look::Look,
    page::{Area, BOX_SIDE, Page, Part, RING, split_choice},
};

/// Where the stroke stands, in cells from the left and from the bottom: over the hills, that it never covers.
const PLACE: (i32, i32) = (8, 26);
/// The columns of the hills that are left out, so that the lowest ones are under the stroke, and the rows under the window.
const HILLS_OUT: (i32, i32) = (130, 14);
/// From the start of a block of the bar to the next one, and the width of one, in cells. They fill it
/// exactly.
const BLOCK_STEP: i32 = 12;
const BLOCK_WIDTH: i32 = 10;

#[derive(Clone, Copy, Default, PartialEq)]
pub struct State {
    pub has_focus: bool,
    pub is_under_mouse: bool,
    pub is_pressed: bool,
    pub is_disabled: bool,
    pub is_checked: bool,
}

/// Milliseconds before the stroke stops: a window that nobody touches costs nothing.
const REST: u32 = 15_000;

/// The time of the animations, `start` being when the window showed something else. Nothing once they are over, or when
/// the user has turned them off.
pub fn moment(start: Instant, has_animations: bool) -> Option<u32> {
    let elapsed = start.elapsed().as_millis() as u32;
    (has_animations && elapsed < REST).then_some(elapsed)
}

impl Mood {
    fn stroke(self) -> &'static Drawing {
        match self {
            Self::Welcoming | Self::Happy => &art::TRAIT_IDLE,
            Self::Working => &art::TRAIT_LOADING,
            Self::Asking => &art::TRAIT_WAITING,
            Self::Leaving => &art::TRAIT_ASLEEP,
            Self::Alarmed => &art::TRAIT_DANGER,
            Self::Sad => &art::TRAIT_ERROR,
        }
    }

    /// The frame shown after this time, to know when the picture changes.
    pub fn frame(self, elapsed: Option<u32>) -> usize {
        self.stroke().frame(elapsed)
    }
}

/// `elapsed` comes from `moment`. `filled` is the part of the bar.
pub fn window(
    canvas: &mut Canvas,
    look: &Look,
    dialog: &Dialog,
    page: &Page,
    elapsed: Option<u32>,
    filled: Option<f32>,
) {
    let (cell, palette) = (look.cell, &look.palette);
    let all = Area {
        x: 0,
        y: 0,
        width: page.width,
        height: page.height,
    };
    canvas.fill(all, palette.surface);
    let hills = if palette.is_dark {
        &art::COAST_NIGHT
    } else {
        &art::COAST_DAY
    };
    let top = page.scene_height - (hills.height - HILLS_OUT.1) * cell;
    canvas.drawing(hills, 0, -HILLS_OUT.0 * cell, top, cell);
    let stroke = dialog.mood.stroke();
    // A short screen leaves less sky: a pixel of the stroke is then one cell instead of two.
    let grain = if page.scene_height >= (PLACE.1 + 2 * stroke.height) * cell {
        2
    } else {
        1
    };
    let top = page.scene_height - (PLACE.1 + grain * stroke.height) * cell;
    let frame = stroke.frame(elapsed);
    canvas.drawing(stroke, frame, PLACE.0 * cell, top, grain * cell);
    let below = Area {
        y: page.scene_height,
        height: page.height - page.scene_height,
        ..all
    };
    canvas.fill(below, palette.surface);
    let shore = Area {
        height: cell,
        ..below
    };
    // A screen without room for the coast has no shore either.
    if page.scene_height > 0 {
        canvas.fill(shore, palette.line_strong);
    }
    if let Some(card) = page.card {
        canvas.card(card, cell, palette.raised, palette.line);
    }
    for (fact, &corner) in dialog.facts.iter().zip(&page.icons) {
        canvas.icon(fact.icon, corner, cell, palette.lamp);
    }
    if let (Some(area), Some(filled)) = (page.bar, filled) {
        bar(canvas, look, area, filled);
    }
}

/// Blocks that fill the bar from the left to the right.
fn bar(canvas: &mut Canvas, look: &Look, area: Area, filled: f32) {
    let (cell, palette) = (look.cell, &look.palette);
    canvas.card(area, cell, palette.raised, palette.line_strong);
    let inside = area.grown(-3 * cell);
    let count = (inside.width / cell + BLOCK_STEP - BLOCK_WIDTH) / BLOCK_STEP;
    for block in 0..(filled * count as f32) as i32 {
        let place = Area {
            x: inside.x + block * BLOCK_STEP * cell,
            width: BLOCK_WIDTH * cell,
            ..inside
        };
        canvas.fill(place, palette.lamp_fill);
    }
}

/// Draws what is behind a control in a canvas of its size, with the focus. Gives the place of the control itself.
pub fn background(canvas: &mut Canvas, look: &Look, all: Area, state: State) -> Area {
    let (cell, palette) = (look.cell, &look.palette);
    canvas.fill(all, palette.surface);
    if state.has_focus {
        canvas.card(all, cell, palette.surface, palette.lamp);
    }
    all.grown(-RING * cell)
}

/// Draws a control in a canvas of its size.
pub fn control(
    canvas: &mut Canvas,
    look: &Look,
    dialog: &Dialog,
    part: Part,
    all: Area,
    state: State,
) {
    let (cell, palette) = (look.cell, &look.palette);
    let area = background(canvas, look, all, state);
    match part {
        Part::Button(index) => {
            let is_main = index == 0 && dialog.buttons.len() > 1;
            button(canvas, look, &dialog.buttons[index], is_main, area, state);
        }
        Part::Choice(index) => choice(canvas, look, &dialog.choices[index], area, state, false),
        Part::CheckBox => {
            let text = dialog.check_box.as_ref().map_or("", |(text, _)| text);
            let side = BOX_SIDE * cell;
            let place = Area {
                y: area.y + (area.height - side) / 2,
                width: side,
                height: side,
                ..area
            };
            check_box(canvas, look, place, state);
            let words = Area {
                x: area.x + 14 * cell,
                width: area.width - 14 * cell,
                ..area
            };
            canvas.text(look.font(Font::Text), palette.ink, words, text, WRAPPED);
        }
        // Windows draws the texts.
        Part::Title | Part::Text | Part::Fact(_) => {}
        // `Cards` draws them.
        #[cfg(windows)]
        Part::Style(_) => {}
    }
}

pub fn button(
    canvas: &mut Canvas,
    look: &Look,
    words: &str,
    is_main: bool,
    area: Area,
    state: State,
) {
    let (cell, palette) = (look.cell, &look.palette);
    let (mut fill, mut border, mut ink) = if is_main {
        (palette.lamp_fill, palette.on_lamp, palette.on_lamp)
    } else {
        (palette.raised, palette.line_strong, palette.ink)
    };
    if state.is_disabled {
        (fill, border) = (palette.raised, palette.line);
        ink = mix(palette.raised, palette.ink, 150);
    } else if state.is_under_mouse || state.is_pressed {
        fill = if is_main {
            palette.lamp_strong
        } else {
            mix(palette.raised, palette.ink, 24)
        };
    }
    canvas.card(area, cell, fill, border);
    let line = 9 * cell;
    let place = Area {
        y: area.y + (area.height - line) / 2 + if state.is_pressed { cell } else { 0 },
        height: line,
        ..area
    };
    canvas.text(look.font(Font::Strong), ink, place, words, CENTERED);
}

/// `has_box` is for the choices that do not exclude each other.
pub fn choice(
    canvas: &mut Canvas,
    look: &Look,
    text: &str,
    area: Area,
    state: State,
    has_box: bool,
) {
    let (cell, palette) = (look.cell, &look.palette);
    let (fill, border) = match (state.is_checked, state.is_under_mouse) {
        (true, _) => (palette.lamp_soft, palette.lamp),
        (false, true) => (palette.raised, palette.line_strong),
        (false, false) => (palette.raised, palette.line),
    };
    canvas.card(area, cell, fill, border);
    let mark = Area {
        x: area.x + 7 * cell,
        y: area.y + 5 * cell,
        width: BOX_SIDE * cell,
        height: BOX_SIDE * cell,
    };
    if has_box {
        check_box(canvas, look, mark, state);
    } else {
        canvas.card(mark, cell, palette.raised, palette.line_strong);
        if state.is_checked {
            canvas.fill(mark.grown(-2 * cell), palette.lamp);
        }
    }
    let (name, detail) = split_choice(text);
    let words = Area {
        x: area.x + 23 * cell,
        y: area.y + 5 * cell,
        width: area.width - 30 * cell,
        height: area.height,
    };
    let height = canvas.text(look.font(Font::Strong), palette.ink, words, name, WRAPPED);
    if let Some(detail) = detail {
        let words = Area {
            y: words.y + height,
            ..words
        };
        canvas.text(
            look.font(Font::Text),
            palette.ink_soft,
            words,
            &detail,
            WRAPPED,
        );
    }
}

fn check_box(canvas: &mut Canvas, look: &Look, area: Area, state: State) {
    let (cell, palette) = (look.cell, &look.palette);
    let is_on = state.is_checked;
    let fill: Color = if is_on {
        palette.lamp_fill
    } else {
        palette.raised
    };
    canvas.card(area, cell, fill, palette.line_strong);
    // The tick, column by column.
    for (x, top) in [(2, 3), (3, 4), (4, 3), (5, 2)] {
        if is_on {
            let place = Area {
                x: area.x + x * cell,
                y: area.y + top * cell,
                width: cell,
                height: 2 * cell,
            };
            canvas.fill(place, palette.on_lamp);
        }
    }
}
