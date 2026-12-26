//! The notices, under the toolbar when there is a page and at the bottom of the others.

use super::newtab::{key, wrapped};
use crate::{
    art::icons,
    geometry::Area,
    notices::{self, Notice},
    pen::{LINE, Pen, SIZE},
    scene::{Id, Role},
};

const LEAST: f64 = 48.0;
const BUTTON: f64 = 28.0;
const CLOSE: (f64, f64) = (36.0, 32.0);
const SPACE: f64 = 8.0;
/// Space on the left of the icon, in a line of the bars and in a box.
const LEFT: f64 = 14.0;
const RIGHT: f64 = 6.0;
/// Between a box and the edges.
const EDGE: f64 = 24.0;

fn size_of_button(pen: &Pen<'_>, name: &str) -> f64 {
    pen.measure(name, SIZE) + 2.0 * (SPACE + pen.cell())
}

/// What is around the text.
fn around(notice: &Notice, pen: &Pen<'_>) -> f64 {
    let button = notice.button.as_ref();
    let button = button.map_or(0.0, |(_, name)| size_of_button(pen, name) + SPACE);
    LEFT + pen.icon_side() + SPACE + SPACE + button + CLOSE.0 + RIGHT
}

/// Everything is said, on several lines if needed: the end of the name of a site matters the most.
fn lines(pen: &Pen<'_>, notice: &Notice, room: f64) -> Vec<String> {
    let whole = format!("{} {}", notice.text, notice.more);
    let letters = (room / pen.letter(SIZE)) as usize;
    wrapped(whole.trim_end(), letters.max(1))
}

/// Draws the notices of a page in lines above it, and returns the height that they take.
pub fn docked(pen: &mut Pen<'_>, place: Area) -> f64 {
    let mut all = notices::of_page(pen.state, pen.texts);
    all.extend(short_message(pen));
    let cell = pen.cell();
    let mut y = place.y;
    for notice in all {
        let lines = lines(pen, &notice, place.width - around(&notice, pen));
        let height = LEAST.max(lines.len() as f64 * LINE + 12.0);
        let area = Area::new(place.x, y, place.width, height);
        pen.fill(area, pen.colors.mist);
        fill(pen, area, &notice, &lines);
        y += height;
        pen.fill(Area::new(place.x, y, place.width, cell), pen.colors.line);
        y += cell;
    }
    y - place.y
}

/// Draws the short message in a box at the bottom.
pub fn floating(pen: &mut Pen<'_>, place: Area) {
    let Some(notice) = short_message(pen) else {
        return;
    };
    let cell = pen.cell();
    let around = around(&notice, pen) + 2.0 * cell;
    let lines = lines(pen, &notice, place.width - 2.0 * EDGE - around);
    let longest = lines
        .iter()
        .map(|line| pen.measure(line, SIZE))
        .fold(0.0, f64::max);
    let size = (
        ((longest + around) / cell).ceil() * cell,
        LEAST.max(lines.len() as f64 * LINE + 12.0) + 2.0 * cell,
    );
    let sharp = |length: f64| (length / cell).floor() * cell;
    let left = sharp(place.x + (place.width - size.0) / 2.0);
    let area = Area::new(left, sharp(place.bottom() - EDGE - size.1), size.0, size.1);
    let shadow = Area::new(area.x + 2.0 * cell, area.y + 2.0 * cell, size.0, size.1);
    pen.rounded(shadow, pen.colors.shade);
    pen.rounded_frame(area, pen.colors.line_strong, pen.colors.raised);
    let inside = Area::new(area.x + cell, area.y, area.width - 2.0 * cell, area.height);
    fill(pen, inside, &notice, &lines);
}

fn short_message(pen: &mut Pen<'_>) -> Option<Notice> {
    let toast = pen.view.toast.as_ref()?;
    pen.wake_in(toast.left(pen.view.now) as u32);
    Some(notices::toast(toast, pen.texts))
}

fn fill(pen: &mut Pen<'_>, area: Area, notice: &Notice, lines: &[String]) {
    let colors = pen.colors;
    let side = pen.icon_side();
    let icon = Area::new(area.x + LEFT, area.y, side, area.height);
    pen.icon(notice.icon, icon, colors.ink_soft);

    let left = icon.right() + SPACE;
    let mut y = area.y + (area.height - lines.len() as f64 * LINE) / 2.0;
    let mut before = 0;
    let first = notice.text.chars().count();
    for line in lines {
        let count = line.chars().count();
        // The end is weaker, and can start in the middle of a line.
        let strong: String = line.chars().take(first.saturating_sub(before)).collect();
        let weak: String = line.chars().skip(first.saturating_sub(before)).collect();
        let size = pen.measure(&strong, SIZE);
        let place = Area::new(left, y, size, LINE);
        pen.text(&strong, place, pen.ink(colors.ink));
        let place = Area::new(left + size, y, pen.measure(&weak, SIZE), LINE);
        pen.text(&weak, place, pen.ink(colors.ink_soft));
        before += count + 1;
        y += LINE;
    }
    let whole = format!("{} {}", notice.text, notice.more);
    let place = Area::new(left, area.y, area.width - (left - area.x), area.height);
    let whole = whole.trim_end().to_owned();
    pen.part(Id::Notice, place, Role::Status, whole);

    let right = area.right() - RIGHT - CLOSE.0;
    let close = Area::new(
        right,
        area.y + (area.height - CLOSE.1) / 2.0,
        CLOSE.0,
        CLOSE.1,
    );
    if let Some(color) = pen.behind(notice.close, false) {
        pen.touched(close, color);
    }
    pen.icon(&icons::X, close, colors.ink_soft);
    let name = pen.texts.get("close");
    pen.part(notice.close, close, Role::Button, name);
    if let Some((id, name)) = &notice.button {
        let size = size_of_button(pen, name);
        let top = area.y + (area.height - BUTTON) / 2.0;
        let place = Area::new(right - SPACE - size, top, size, BUTTON);
        key(pen, *id, place, name.clone(), SPACE);
        if let Some(part) = pen.scene.parts.last_mut() {
            // The same button about something else is another button. What follows the text can be a count that grows.
            part.value.clone_from(&notice.text);
        }
    }
}
