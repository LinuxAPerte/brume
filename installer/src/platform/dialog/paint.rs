//! What the window shows: the hills, the stroke, and the controls in the colours of Brume.

use std::time::Instant;

use super::{
    Dialog, Mood,
    art::{self, Drawing},
    canvas::{CENTERED, Canvas, WRAPPED},
    colors::{Color, Font, Palette, mix},
    look::Look,
    page::{Area, BOX_SIDE, Page, Part, RING, split_choice},
};

/// Where the stroke stands, in cells from the left and from the bottom: over the hills, that it never covers.
const PLACE: (i32, i32) = (18, 26);
/// The sky over the stroke, in cells.
const OVER_STROKE: i32 = 6;
/// The columns of the hills that are left out, so that the lowest ones are under the stroke, and the rows under the window.
const HILLS_OUT: (i32, i32) = (130, 14);
/// The colour of each hill in the light then in the dark, from the farthest one.
const HILLS: [[Color; 3]; 2] = [
    [0xbed4ff, 0x6b92ff, 0x1f3df0],
    [0x1a266e, 0x1f3df0, 0x7fb0ff],
];
/// From the start of a block of the bar to the next one, and the width of one, in cells. They fill it
/// exactly.
const BLOCK_STEP: i32 = 12;
const BLOCK_WIDTH: i32 = 10;

#[derive(Clone, Copy, Default, PartialEq)]
pub struct State {
    pub has_focus: bool,
    pub is_pressed: bool,
    pub is_disabled: bool,
    /// Out of 255: how much the mouse lights it, and how much it is chosen. A change goes through what is between.
    pub light: u32,
    pub checked: u32,
}

/// The coast at one moment.
pub struct Scene {
    /// The frame of the stroke.
    pub frame: usize,
    /// Pixels from the top of the window.
    pub shore: i32,
    /// Pixels between each hill and its usual place, from the farthest one.
    pub hills: [(i32, i32); 3],
    /// How much the card of the facts is there, out of 255.
    pub card: u32,
}

/// Milliseconds before the stroke stops: a window that nobody touches costs nothing.
const REST: u32 = 15_000;

/// The time of the animations, `start` being when the window showed something else. Nothing once they are over, or when
/// the user has turned them off.
pub fn moment(start: Instant, has_animations: bool) -> Option<u32> {
    let elapsed = start.elapsed().as_millis() as u32;
    (has_animations && elapsed < REST).then_some(elapsed)
}

/// Milliseconds before everything is still.
pub fn rest(start: Instant) -> f32 {
    (REST as f32 - start.elapsed().as_secs_f32() * 1000.0).max(0.0)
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

/// Draws a part that is only read in a canvas of its size.
pub fn text(
    canvas: &mut Canvas,
    look: &Look,
    (dialog, page): (&Dialog, &Page),
    part: Part,
    all: Area,
) {
    if let Some((font, ink, words)) = words(look, dialog, page, part) {
        let ground = match part {
            Part::Fact(_) => look.palette.raised,
            _ => look.palette.surface,
        };
        canvas.fill(all, ground);
        canvas.text(look.font(font), ink, all, words, WRAPPED);
    }
}

/// The font, the colour and the words of such a part.
fn words<'a>(
    look: &Look,
    dialog: &'a Dialog,
    page: &Page,
    part: Part,
) -> Option<(Font, Color, &'a str)> {
    let is_large = page.has_large_title;
    let palette = &look.palette;
    match part {
        Part::Title => Some((Font::Title { is_large }, palette.ink, &dialog.title)),
        Part::Text => Some((Font::Text, palette.ink_soft, &dialog.text)),
        Part::Fact(index) => Some((Font::Text, palette.ink, &dialog.facts[index].text)),
        Part::Choice(_) | Part::CheckBox | Part::Button(_) => None,
    }
}

/// `filled` is the part of the bar. `draw_behind` draws what the hills cover.
pub fn window(
    canvas: &mut Canvas,
    look: &Look,
    dialog: &Dialog,
    page: &Page,
    scene: &Scene,
    filled: Option<f32>,
    draw_behind: impl FnOnce(&mut Canvas),
) {
    let (cell, palette) = (look.cell, &look.palette);
    let all = Area {
        x: 0,
        y: 0,
        width: page.width,
        height: page.height,
    };
    canvas.fill(all, palette.surface);
    draw_behind(canvas);
    let hills = if palette.is_dark {
        &art::COAST_NIGHT
    } else {
        &art::COAST_DAY
    };
    let top = scene.shore - (hills.height - HILLS_OUT.1) * cell;
    for (color, (x, y)) in (HILLS[usize::from(palette.is_dark)].into_iter()).zip(scene.hills) {
        canvas.layer(hills, color, (x - HILLS_OUT.0 * cell, top + y), cell);
    }
    let stroke = dialog.mood.stroke();
    // A pixel of the stroke is two cells when there is enough sky.
    let sky = scene.shore - (PLACE.1 + OVER_STROKE) * cell;
    let grain = (sky / stroke.height).clamp(cell, 2 * cell);
    let top = scene.shore + scene.hills[2].1 - PLACE.1 * cell - grain * stroke.height;
    canvas.drawing(stroke, scene.frame, PLACE.0 * cell, top, grain);
    let below = Area {
        y: scene.shore,
        height: page.height - scene.shore,
        ..all
    };
    canvas.fill(below, palette.surface);
    let shore = Area {
        height: cell,
        ..below
    };
    canvas.fill(shore, palette.line_strong);
    let fresh = |color| mix(palette.surface, color, scene.card);
    if let Some(card) = page.card {
        canvas.card(card, cell, fresh(palette.raised), fresh(palette.line));
    }
    for (fact, &corner) in dialog.facts.iter().zip(&page.icons) {
        canvas.icon(fact.icon, corner, cell, fresh(palette.lamp));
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
    for block in 0..count {
        let part = (filled * count as f32 - block as f32).clamp(0.0, 1.0);
        let place = Area {
            x: inside.x + block * BLOCK_STEP * cell,
            width: (part * (BLOCK_WIDTH * cell) as f32) as i32,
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
        Part::Choice(index) => {
            let palette = &look.palette;
            let (fill, border) = choice_colors(palette, state);
            canvas.card(area, cell, fill, border);
            choice(canvas, look, &dialog.choices[index], area, state.checked);
        }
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
        // See `words`.
        Part::Title | Part::Text | Part::Fact(_) => {}
    }
}

fn button(canvas: &mut Canvas, look: &Look, words: &str, is_main: bool, area: Area, state: State) {
    let (cell, palette) = (look.cell, &look.palette);
    let (mut fill, mut border, mut ink) = if is_main {
        (palette.lamp_fill, palette.on_lamp, palette.on_lamp)
    } else {
        (palette.raised, palette.line_strong, palette.ink)
    };
    if state.is_disabled {
        (fill, border) = (palette.raised, palette.line);
        ink = mix(palette.raised, palette.ink, 150);
    } else {
        let lit = if is_main {
            palette.lamp_strong
        } else {
            mix(palette.raised, palette.ink, 24)
        };
        fill = mix(fill, lit, if state.is_pressed { 255 } else { state.light });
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

/// What is behind the words of a choice, and its border.
pub fn choice_colors(palette: &Palette, state: State) -> (Color, Color) {
    let border = mix(palette.line, palette.line_strong, state.light);
    (
        mix(palette.raised, palette.lamp_soft, state.checked),
        mix(border, palette.lamp, state.checked),
    )
}

/// The mark and the words of a choice.
pub fn choice(canvas: &mut Canvas, look: &Look, text: &str, area: Area, checked: u32) {
    let (cell, palette) = (look.cell, &look.palette);
    let mark = Area {
        x: area.x + 7 * cell,
        y: area.y + 5 * cell,
        width: BOX_SIDE * cell,
        height: BOX_SIDE * cell,
    };
    canvas.card(mark, cell, palette.raised, palette.line_strong);
    let dot = mix(palette.raised, palette.lamp, checked);
    canvas.fill(mark.grown(-2 * cell), dot);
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
    let fill = mix(palette.raised, palette.lamp_fill, state.checked);
    canvas.card(area, cell, fill, palette.line_strong);
    // The tick, column by column.
    for (x, top) in [(2, 3), (3, 4), (4, 3), (5, 2)] {
        let place = Area {
            x: area.x + x * cell,
            y: area.y + top * cell,
            width: cell,
            height: 2 * cell,
        };
        canvas.fill(place, mix(fill, palette.on_lamp, state.checked));
    }
}
