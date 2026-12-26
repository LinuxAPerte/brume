//! The question of a page, above it.

use super::{
    controls::{self, CONTROL as BUTTON, Written, button, button_width},
    newtab::wrapped,
};
use crate::{
    art::icons,
    asking::Asking,
    canvas::Clip,
    fonts::{self, TITLE},
    geometry::Area,
    guard::Answer,
    pen::{Ink, LINE, Pen, SIZE},
    question::{Choice, Line, sheet},
    scene::{Id, Role},
    theme::Color,
};

/// Width under the address, and in the middle of the page.
const DOCKED: f64 = 384.0;
const CENTRED: f64 = 440.0;
const PADDING: f64 = 16.0;
/// Between two parts.
const GAP: f64 = 12.0;
const TITLE_LINE: f64 = 28.0;
/// Why nothing happened, under the buttons.
const HINT: f64 = 11.0;
const HINT_LINE: f64 = 16.0;
const CHECK: f64 = 20.0;
/// Between the box and the edge of the window.
const EDGE: f64 = 8.0;

/// A text that starts new lines itself. Nothing of it is lost.
fn paragraphs(text: &str, letters: usize) -> Vec<String> {
    let lines = text.lines().flat_map(|line| {
        let line: String = line
            .chars()
            .map(|letter| if letter.is_control() { ' ' } else { letter })
            .collect();
        wrapped(&line, letters)
    });
    lines.collect()
}

/// Draws the question, and returns the place that it takes, with its shadow. `page` is under it.
pub fn draw(pen: &mut Pen<'_>, asking: &Asking, page: Area) -> Area {
    let sheet = sheet(&asking.question, pen.texts);
    let said = sheet.said();
    let cell = pen.cell();
    let edge = PADDING + cell;
    let wide = if sheet.is_docked { DOCKED } else { CENTRED };
    let wide = wide.min(pen.width - 2.0 * EDGE);
    let inside = wide - 2.0 * edge;
    let side = pen.icon_side();
    let title = Ink {
        weight: TITLE,
        size: 11.0 * cell,
        line: TITLE_LINE,
        ..pen.ink(pen.colors.ink)
    };
    let fits = |room: f64| ((room / pen.letter(SIZE)) as usize).max(1);
    let letters = (inside / (fonts::advance(TITLE) * title.size)) as usize;
    let titles = lines_of(&sheet.title, letters.max(1));
    let before = if sheet.icon.is_some() {
        side + 10.0
    } else {
        0.0
    };
    let text = lines_of(&sheet.text, fits(inside - before));
    let fault = lines_of(&sheet.fault, fits(inside));
    let warning = lines_of(&sheet.warning, fits(inside));
    let room = inside - 2.0 * GAP;
    let written = paragraphs(&sheet.written, fits(room));
    let shown = ((0.4 * pen.height / LINE) as usize).clamp(1, written.len().max(1));
    let box_height = shown as f64 * LINE + GAP;

    let mut heights = vec![
        titles.len() as f64 * TITLE_LINE,
        fault.len() as f64 * LINE,
        text.len() as f64 * LINE,
        warning.len() as f64 * LINE,
        BUTTON,
    ];
    if !written.is_empty() {
        heights.push(box_height);
    }
    for field in &sheet.fields {
        heights.push(BUTTON + if field.has_label { LINE } else { 0.0 });
    }
    if sheet.check.is_some() {
        heights.push(CHECK);
    }
    heights.retain(|&height| height > 0.0);
    let height = heights.iter().sum::<f64>() + (heights.len() - 1) as f64 * GAP + 2.0 * edge;

    let sharp = |length: f64| (length / cell).floor() * cell;
    let (left, top) = match pen.field.filter(|_| sheet.is_docked) {
        Some(field) => (field.x, page.y),
        None => (
            page.x + (page.width - wide) / 2.0,
            page.y + 0.15 * page.height,
        ),
    };
    let left = left.min(pen.width - wide - EDGE).max(EDGE);
    let top = top.min(pen.height - height - EDGE).max(0.0);
    let all = Area::new(sharp(left), sharp(top), wide, height);
    let shadow = Area::new(all.x + 2.0 * cell, all.y + 2.0 * cell, wide, height);
    let colors = pen.colors;
    pen.rounded(shadow, colors.shade);
    pen.rounded_frame(all, colors.line_strong, colors.raised);
    pen.part(Id::QuestionFrame, all, Role::None, String::new());

    let left = all.x + edge;
    let mut y = all.y + edge;
    let place = Area::new(left, y, inside, height - 2.0 * edge);
    let hint = match asking.refusal {
        Answer::Yes => String::new(),
        Answer::TooSoon => pen.texts.get("ask.too-soon"),
        Answer::DidNotMove => pen.texts.get("ask.still"),
    };
    let read = [said.as_str(), &hint].join(" ");
    pen.part(
        Id::Question,
        place,
        Role::Status,
        read.trim_end().to_owned(),
    );
    if !titles.is_empty() {
        for line in &titles {
            pen.text(line, Area::new(left, y, inside, TITLE_LINE), title);
            y += TITLE_LINE;
        }
        y += GAP;
    }
    y = block(pen, &fault, Area::new(left, y, inside, 0.0), colors.danger);
    if let Some(icon) = sheet.icon {
        pen.icon(icon, Area::new(left, y, side, LINE), colors.ink_soft);
    }
    y = block(
        pen,
        &text,
        Area::new(left + before, y, inside - before, 0.0),
        colors.ink,
    );
    if !written.is_empty() {
        message(
            pen,
            &written,
            Area::new(left, y, inside, box_height),
            asking,
        );
        y += box_height + GAP;
    }
    y = block(pen, &warning, Area::new(left, y, inside, 0.0), colors.ink);
    for line in sheet.fields {
        if line.has_label {
            let place = Area::new(left, y, inside, LINE);
            pen.text(&line.name, place, pen.ink(colors.ink));
            y += LINE;
        }
        field(pen, Area::new(left, y, inside, BUTTON), line, asking);
        y += BUTTON + GAP;
    }
    if let Some(name) = sheet.check {
        let area = Area::new(left, y, inside, CHECK);
        check(pen, area, name, asking);
        y += CHECK + GAP;
    }
    buttons(
        pen,
        Area::new(left, y, inside, BUTTON),
        &sheet.choices,
        asking,
        &said,
    );
    // In the margin: a button that moves would have to wait again.
    let small = Ink {
        size: HINT,
        line: HINT_LINE,
        ..pen.ink(pen.colors.danger)
    };
    let wide_hint = pen.measure(&hint, HINT);
    let place = Area::new(left + inside - wide_hint, y + BUTTON, wide_hint, HINT_LINE);
    pen.text(&hint, place, small);
    Area::new(all.x, all.y, wide + 2.0 * cell, height + 2.0 * cell)
}

fn lines_of(text: &str, letters: usize) -> Vec<String> {
    if text.is_empty() {
        Vec::new()
    } else {
        wrapped(text, letters)
    }
}

/// Writes lines from the top of `area`, and returns where the next part starts.
fn block(pen: &mut Pen<'_>, lines: &[String], area: Area, color: Color) -> f64 {
    let mut y = area.y;
    for line in lines {
        let place = Area::new(area.x, y, area.width, LINE);
        pen.text(line, place, pen.ink(color));
        y += LINE;
    }
    if lines.is_empty() { y } else { y + GAP }
}

/// What the page wrote, in a box of the colour of the pages. A long one is scrolled.
fn message(pen: &mut Pen<'_>, lines: &[String], area: Area, asking: &Asking) {
    let colors = pen.colors;
    let cell = pen.cell();
    pen.notched(area, colors.surface);
    let shown = ((area.height - GAP) / LINE).round() as usize;
    let hidden = lines.len().saturating_sub(shown);
    let first = (asking.scroll.max(0.0) as usize).min(hidden);
    pen.scrolls.question = first as f64;
    let former = pen.clip;
    pen.clip = Clip::sharp(pen.units.rect(area));
    let mut y = area.y + GAP / 2.0;
    for line in &lines[first..first + shown] {
        let place = Area::new(area.x + GAP, y, area.width - 2.0 * GAP, LINE);
        pen.text(line, place, pen.ink(colors.ink_soft));
        y += LINE;
    }
    pen.clip = former;
    if hidden > 0 {
        let long = area.height - 2.0 * cell;
        let part = |count: usize| long * count as f64 / lines.len() as f64;
        let place = Area::new(
            area.right() - 2.0 * cell,
            area.y + cell + part(first),
            cell,
            part(shown).max(4.0 * cell),
        );
        pen.fill(place, colors.line_strong);
    }
}

fn field(pen: &mut Pen<'_>, area: Area, line: Line, asking: &Asking) {
    let text = if line.id == Id::Password {
        "•".repeat(asking.text_of(line.id).chars().count())
    } else {
        asking.text_of(line.id).to_owned()
    };
    let written = Written {
        text: &text,
        is_writing: asking.writing == Some(line.id),
        has_keyboard: asking.current == Some(line.id),
        ..Written::default()
    };
    controls::field(pen, line.id, area, line.name, written);
}

fn check(pen: &mut Pen<'_>, area: Area, name: String, asking: &Asking) {
    let colors = pen.colors;
    let cell = pen.cell();
    let square = Area::new(area.x, area.y, CHECK, CHECK);
    let inside = if asking.is_checked {
        colors.lamp_fill
    } else {
        colors.surface
    };
    pen.framed(square, colors.line_strong, inside);
    if asking.is_checked {
        pen.icon(&icons::SMALL_CHECK, square, colors.on_lamp);
    } else if let Some(color) = pen.behind(Id::Remember, false) {
        pen.touched(square.inside(cell), color);
    }
    let left = square.right() + 10.0;
    let place = Area::new(left, area.y, area.right() - left, area.height);
    pen.shortened(&name, place, pen.ink(colors.ink));
    let is_current = asking.current == Some(Id::Remember);
    let part = pen.part(Id::Remember, area, Role::Check, name);
    part.is_selected = asking.is_checked;
    part.has_keyboard = is_current;
    if is_current {
        pen.focus(square);
    }
}

/// From the right, as large as their names.
fn buttons(pen: &mut Pen<'_>, area: Area, choices: &[Choice], asking: &Asking, said: &str) {
    let mut right = area.right();
    let first = pen.scene.parts.len();
    let turn = pen.view.question_turn;
    for choice in choices.iter().rev() {
        let size = button_width(pen, &choice.name);
        let place = Area::new(right - size, area.y, size, area.height);
        right -= size + 8.0;
        let is_current = asking.current == Some(choice.id);
        let name = choice.name.clone();
        let part = button(pen, choice.id, place, name, choice.is_primary, is_current);
        // The same button in another question is another button.
        part.value = format!("{turn} {said}");
    }
    // They are read from left to right.
    pen.scene.parts[first..].reverse();
}
