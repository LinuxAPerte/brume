//! The panel of the Mullvad mode, under its button.

use super::{
    BAR,
    controls::{CONTROL, button, button_width, follow, frame, scroll_mark, switch},
    newtab::wrapped,
    toolbar,
};
use crate::{
    canvas::Clip,
    fonts::{self, TITLE},
    geometry::Area,
    mullvad::{self, Panel, Step},
    pen::{Ink, LINE, Pen, SIZE},
    scene::{Id, Role},
};

/// Width under the button, and in the middle of the page.
const DOCKED: f64 = 384.0;
const CENTRED: f64 = 440.0;
const PADDING: f64 = 16.0;
/// Between two parts, and between a box and what it holds.
const GAP: f64 = 12.0;
const TITLE_LINE: f64 = 28.0;
/// Between the title and the text that explains it, and between two buttons.
const SPACE: f64 = 8.0;
/// Between the box and the edge of the window, on its sides and under it.
const EDGE: f64 = 8.0;
const UNDER: f64 = 16.0;
/// Between a text and its switch.
const APART: f64 = 24.0;
const SWITCH: (f64, f64) = (44.0, 24.0);

/// A part of the panel, with its texts cut in lines.
enum Block {
    Mode {
        titles: Vec<String>,
        details: Vec<String>,
    },
    Failure(Vec<String>),
    Status(Vec<String>),
    Check,
}

impl Block {
    fn height(&self, cell: f64) -> f64 {
        let lines = |lines: &[String]| lines.len() as f64 * LINE;
        match self {
            Self::Mode { titles, details } => {
                titles.len() as f64 * TITLE_LINE + SPACE + lines(details)
            }
            Self::Failure(texts) => lines(texts) + CONTROL + 3.0 * GAP + 2.0 * cell,
            Self::Status(texts) => lines(texts),
            Self::Check => CONTROL,
        }
    }

    const fn holds(&self, step: Step) -> bool {
        match step {
            Step::Switch => matches!(self, Self::Mode { .. }),
            Step::Anyway | Step::Probe => matches!(self, Self::Failure(_)),
            Step::Check => matches!(self, Self::Check),
        }
    }
}

/// From top to bottom.
fn blocks(pen: &Pen<'_>, inside: f64) -> Vec<Block> {
    let cut = |text: &str, room: f64| wrapped(text, ((room / pen.letter(SIZE)) as usize).max(1));
    let room = inside - SWITCH.0 - APART;
    let letters = (room / (fonts::advance(TITLE) * 11.0 * pen.cell())) as usize;
    let mut blocks = vec![Block::Mode {
        titles: wrapped(&pen.texts.get("mullvad.title"), letters.max(1)),
        details: cut(&pen.texts.get("mullvad.detail"), room),
    }];
    if let Some(text) = mullvad::failure(pen.state, pen.view.probing, pen.texts) {
        let room = inside - 2.0 * (GAP + pen.cell());
        blocks.push(Block::Failure(cut(&text, room)));
    }
    let status = mullvad::status(pen.state);
    if status != "off" {
        let text = pen.texts.get(&format!("mullvad.{status}"));
        blocks.push(Block::Status(cut(&text, inside)));
    }
    if status == "unreachable" {
        blocks.push(Block::Check);
    }
    blocks
}

/// Draws the panel, and returns the place that it takes, with its shadow. `page` is under it.
pub fn draw(pen: &mut Pen<'_>, panel: &Panel, page: Area) -> Area {
    let cell = pen.cell();
    let edge = PADDING + cell;
    let button = toolbar::before_downloads(pen);
    // Without its button, in the full screen, it is in the middle.
    let wide = if button.is_some() { DOCKED } else { CENTRED };
    let wide = wide.min(pen.width - 2.0 * EDGE);
    let inside = wide - 2.0 * edge;
    let sharp = |length: f64| (length / cell).floor() * cell;
    let (left, top) = match button {
        Some((right, middle)) => (right - wide, middle + BAR / 2.0),
        None => (page.x + (page.width - wide) / 2.0, 0.22 * pen.height),
    };
    let left = left.min(pen.width - wide - EDGE).max(EDGE);

    let blocks = blocks(pen, inside);
    let whole = blocks
        .iter()
        .map(|block| block.height(cell) + GAP)
        .sum::<f64>();
    let content = whole - GAP;
    let room = pen.height - top - UNDER - 2.0 * edge;
    let shown = content.min(room).max(LINE);
    let all = Area::new(sharp(left), sharp(top), wide, shown + 2.0 * edge);
    let place = frame(pen, all, Id::MullvadFrame);

    let hidden = (content - shown).max(0.0);
    let mut scroll = panel.scroll.clamp(0.0, hidden);
    let mut top = 0.0;
    for block in blocks.iter().filter(|_| panel.is_followed) {
        let height = block.height(cell);
        if panel.current.is_some_and(|step| block.holds(step)) {
            // The buttons are at the end of a block.
            scroll = scroll.min(top).max(top + height - shown);
        }
        top += height + GAP;
    }
    pen.scrolls.panel = scroll;
    let former = pen.clip;
    if hidden > 0.0 {
        pen.clip = Clip::sharp(pen.units.rect(all.inside(cell)));
    }
    let mut y = all.y + edge - scroll;
    for block in &blocks {
        let area = Area::new(all.x + edge, y, inside, block.height(cell));
        draw_block(pen, panel, block, area);
        y = area.bottom() + GAP;
    }
    pen.clip = former;
    // Away from the corners of the panel, which have the same color.
    let long = all.height - 6.0 * cell;
    let side = Area::new(all.right() - 3.0 * cell, all.y + 3.0 * cell, cell, long);
    scroll_mark(pen, side, shown, content, scroll);
    place
}

/// Writes lines from the top of `area`, and returns where the next one goes.
fn write(pen: &mut Pen<'_>, lines: &[String], area: Area, ink: Ink) -> f64 {
    let mut y = area.y;
    for line in lines {
        pen.text(line, Area::new(area.x, y, area.width, ink.line), ink);
        y += ink.line;
    }
    y
}

fn draw_block(pen: &mut Pen<'_>, panel: &Panel, block: &Block, area: Area) {
    let colors = pen.colors;
    let soft = pen.ink(colors.ink_soft);
    match block {
        Block::Mode { titles, details } => {
            let title = Ink {
                weight: TITLE,
                size: 11.0 * pen.cell(),
                line: TITLE_LINE,
                ..pen.ink(colors.ink)
            };
            let text = Area {
                width: area.width - SWITCH.0 - APART,
                ..area
            };
            let y = write(pen, titles, text, title) + SPACE;
            write(pen, details, Area { y, ..text }, soft);
            let left = area.right() - SWITCH.0;
            let place = Area::new(left, area.y, SWITCH.0, area.height);
            let place = place.middle(SWITCH.0, SWITCH.1);
            let is_on = mullvad::is_on(pen.state, pen.view.probing);
            // Its name presses it too.
            let name = ["mullvad.title", "mullvad.detail"].map(|key| pen.texts.get(key));
            let id = Id::MullvadStep(Step::Switch);
            switch(pen, id, place, area, is_on, true).name = name.join(". ");
            follow(pen, id, panel.current.map(Id::MullvadStep), place);
        }
        Block::Failure(texts) => {
            pen.framed(area, colors.lamp, colors.lamp_soft);
            let inner = area.inside(GAP + pen.cell());
            write(pen, texts, inner, pen.ink(colors.ink));
            let text = Area {
                height: texts.len() as f64 * LINE,
                ..inner
            };
            let said = mullvad::failure(pen.state, pen.view.probing, pen.texts);
            pen.part(
                Id::MullvadText,
                text,
                Role::Status,
                said.unwrap_or_default(),
            );
            let end = step(pen, panel, Step::Probe, "retry", inner);
            let rest = Area {
                width: end - SPACE - inner.x,
                ..inner
            };
            step(pen, panel, Step::Anyway, "mullvad.anyway", rest);
        }
        Block::Status(texts) => {
            write(pen, texts, area, soft);
            let status = mullvad::status(pen.state);
            let said = pen.texts.get(&format!("mullvad.{status}"));
            pen.part(Id::MullvadText, area, Role::Status, said);
        }
        Block::Check => {
            step(pen, panel, Step::Check, "retry", area);
        }
    }
}

/// A button in the corner of `area`, at the bottom right. Returns where it starts.
fn step(pen: &mut Pen<'_>, panel: &Panel, step: Step, name: &str, area: Area) -> f64 {
    let name = pen.texts.get(name);
    let size = button_width(pen, &name);
    let left = area.right() - size;
    let place = Area::new(left, area.bottom() - CONTROL, size, CONTROL);
    let is_current = panel.current == Some(step);
    let is_primary = step == Step::Probe;
    button(
        pen,
        Id::MullvadStep(step),
        place,
        name,
        is_primary,
        is_current,
    );
    left
}
