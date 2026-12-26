//! The panel of the saved passwords, under its button.

use super::{
    BAR,
    controls::{follow, frame, scroll_mark},
    newtab::wrapped,
};
use crate::{
    art::icons,
    canvas::Clip,
    fonts::TITLE,
    geometry::Area,
    pen::{Ink, LINE, Pen, SIZE},
    scene::{Id, Role},
    vault::{self, Panel},
};

/// Width under the button, and in the middle of the page.
const DOCKED: f64 = 320.0;
const CENTRED: f64 = 440.0;
const PADDING: f64 = 16.0;
const GAP: f64 = 10.0;
const TITLE_LINE: f64 = 28.0;
/// Between the box and the edge of the window, on its sides and under it.
const EDGE: f64 = 8.0;
const UNDER: f64 = 16.0;
/// The names are under the title, and not their frame.
const OUT: f64 = 6.0;
/// Before the icon of a line, between it and its name, and after it.
const LEFT: f64 = 6.0;
const SPACE: f64 = 10.0;
/// Above and under the name.
const AROUND: f64 = 6.0;
/// The list, at most, as a part of the window.
const MOST: f64 = 0.4;

struct Line {
    id: u32,
    name: String,
    /// Never cut: two accounts can differ by their end alone.
    texts: Vec<String>,
}

impl Line {
    fn height(&self) -> f64 {
        self.texts.len() as f64 * LINE + 2.0 * AROUND
    }
}

/// Draws the panel, and returns the place that it takes, with its shadow. `page` is under it.
pub fn draw(pen: &mut Pen<'_>, panel: &Panel, page: Area) -> Area {
    let cell = pen.cell();
    let edge = PADDING + cell;
    // Without its button, in the full screen, it is in the middle.
    let wide = if pen.field.is_some() { DOCKED } else { CENTRED };
    let wide = wide.min(pen.width - 2.0 * EDGE);
    let inside = wide - 2.0 * edge;
    let cut = |text: &str, room: f64| wrapped(text, ((room / pen.letter(SIZE)) as usize).max(1));
    let title = pen.texts.get("vault.title");
    let detail = pen.texts.get("vault.fill-detail");
    let details = cut(&detail, inside);
    let room = inside + 2.0 * OUT - LEFT - pen.icon_side() - 2.0 * SPACE;
    let accounts = vault::accounts(pen.state).map(|login| {
        let name = vault::name(login, pen.texts);
        Line {
            id: login.id,
            texts: cut(&name, room),
            name,
        }
    });
    let lines: Vec<Line> = accounts.collect();

    let sharp = |length: f64| (length / cell).floor() * cell;
    let (left, top) = match pen.field {
        Some(field) => (field.right() - wide, field.y + (field.height + BAR) / 2.0),
        None => (page.x + (page.width - wide) / 2.0, 0.22 * pen.height),
    };
    let left = left.min(pen.width - wide - EDGE).max(EDGE);
    let around = 2.0 * (edge + GAP) + TITLE_LINE + details.len() as f64 * LINE;
    let whole = lines.iter().map(Line::height).sum::<f64>();
    let room = pen.height - top - UNDER - around;
    let shown = whole.min(MOST * pen.height).min(room).max(LINE);
    let all = Area::new(sharp(left), sharp(top), wide, around + shown);
    let place = frame(pen, all, Id::AccountsFrame);

    let colors = pen.colors;
    let mut text = Area::new(all.x + edge, all.y + edge, inside, TITLE_LINE);
    let said = Area {
        height: TITLE_LINE + GAP + details.len() as f64 * LINE,
        ..text
    };
    let large = Ink {
        weight: TITLE,
        size: 11.0 * cell,
        line: TITLE_LINE,
        ..pen.ink(colors.ink)
    };
    pen.text(&title, text, large);
    text = Area::new(text.x, text.bottom() + GAP, inside, LINE);
    for detail in &details {
        pen.text(detail, text, pen.ink(colors.ink_soft));
        text.y += LINE;
    }
    pen.part(
        Id::AccountsTitle,
        said,
        Role::Status,
        format!("{title}. {detail}"),
    );
    let list = Area::new(all.x + edge - OUT, text.y + GAP, inside + 2.0 * OUT, shown);
    draw_lines(pen, panel, &lines, list, whole);
    place
}

fn draw_lines(pen: &mut Pen<'_>, panel: &Panel, lines: &[Line], area: Area, whole: f64) {
    let hidden = (whole - area.height).max(0.0);
    let mut scroll = panel.scroll.clamp(0.0, hidden);
    let mut top = 0.0;
    for line in lines.iter().filter(|_| panel.is_followed) {
        if panel.current == Some(Id::Account(line.id)) {
            scroll = scroll.min(top).max(top + line.height() - area.height);
        }
        top += line.height();
    }
    pen.scrolls.panel = scroll;
    let former = pen.clip;
    if hidden > 0.0 {
        pen.clip = Clip::sharp(pen.units.rect(area));
    }
    let mut y = area.y - scroll;
    for line in lines {
        let place = Area::new(area.x, y, area.width, line.height());
        draw_line(pen, panel, line, place);
        y += place.height;
    }
    pen.clip = former;
    let cell = pen.cell();
    let side = Area::new(area.right() + cell, area.y, cell, area.height);
    scroll_mark(pen, side, area.height, whole, scroll);
}

fn draw_line(pen: &mut Pen<'_>, panel: &Panel, line: &Line, area: Area) {
    let colors = pen.colors;
    let id = Id::Account(line.id);
    let is_hovered = pen.view.hover == Some(id);
    let is_current = is_hovered || panel.current == Some(id);
    if is_current {
        let is_pressed = is_hovered && pen.view.pressed == Some(id);
        pen.fill(
            area,
            if is_pressed {
                colors.press
            } else {
                colors.lamp_soft
            },
        );
    }
    let color = if is_current {
        colors.ink
    } else {
        colors.ink_soft
    };
    let side = pen.icon_side();
    let first = Area::new(area.x + LEFT, area.y, side, LINE + 2.0 * AROUND);
    pen.icon(&icons::KEY, first, color);
    let left = first.right() + SPACE;
    let mut text = Area::new(left, area.y + AROUND, area.right() - SPACE - left, LINE);
    for part in &line.texts {
        pen.text(part, text, pen.ink(colors.ink));
        text.y += LINE;
    }
    pen.part(id, area, Role::Button, line.name.clone());
    // Inside the line: the edges of the list would cut it.
    follow(pen, id, panel.current, area.inside(2.0 * pen.cell()));
}
