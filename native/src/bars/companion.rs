//! The stroke at the bottom of the tabs: it shows what the browser is doing.

use super::newtab::wrapped;
use crate::{
    geometry::Area,
    pen::{Ink, Pen},
    state::{Kind, State},
};

pub const HEIGHT: f64 = 72.0;

/// Milliseconds before it stops moving when nothing happens.
const REST: u64 = 15_000;

pub fn mood(state: &State, is_looking: bool) -> &'static str {
    let has = |wanted: &str| state.downloads.iter().any(|item| item.state == wanted);
    let page = state.page.as_ref();
    if page.is_some_and(|page| !page.sealed.is_empty()) || has("dangerous") {
        return "danger";
    }
    if state.question.is_some() {
        return "waiting";
    }
    if let Some(problem) = page.and_then(|page| page.problem.as_ref()) {
        let is_proxy_gone = state.settings.mullvad && state.proxy == "unreachable";
        return match (problem.kind.as_str(), problem.error.as_str()) {
            ("unencrypted", _) => "waiting",
            ("blocked", _) => "danger",
            ("crashed", _) => "error",
            _ if is_proxy_gone => "error",
            (_, "certificate") => "danger",
            (_, "offline") => "asleep",
            (_, "sign-in" | "proxy-sign-in") => "waiting",
            // A search that found nothing is over, so nothing is looked for any more.
            _ => "error",
        };
    }
    if is_looking {
        return "searching";
    }
    let page = page.filter(|page| page.kind == Kind::Page);
    if page.is_some_and(|page| page.loading) {
        return "loading";
    }
    if has("running") {
        return "downloading";
    }
    if page.is_some_and(|page| !page.painted) {
        return "asleep";
    }
    "idle"
}

pub fn draw(pen: &mut Pen<'_>, area: Area) {
    let mood = mood(pen.state, pen.view.is_looking());
    let cell = pen.cell();
    pen.fill(Area::new(area.x, area.y, area.width, cell), pen.colors.line);
    let inner = Area::new(
        area.x + 12.0,
        area.y + cell + 8.0,
        area.width - 24.0,
        28.0 * cell,
    );
    let drawing = pen.gallery.stroke(&format!("trait-{mood}"));
    let elapsed = pen.view.now.saturating_sub(pen.view.mood_since);
    let picture = if pen.view.moves() && elapsed < REST {
        let (picture, next) = drawing.at(elapsed);
        pen.wake_in(next);
        picture
    } else {
        &drawing.still
    };
    pen.picture(picture, inner.x, inner.y, pen.units.cell);
    let left = inner.x + 36.0 * cell + 8.0;
    let is_danger = mood == "danger";
    let color = if is_danger {
        pen.colors.danger
    } else {
        pen.colors.ink_soft
    };
    let ink = Ink {
        weight: if is_danger { 650 } else { pen.colors.weight },
        size: 12.0,
        line: 16.0,
        ..pen.ink(color)
    };
    let text = pen.texts.get(&format!("mood.{mood}"));
    let room = inner.right() - left;
    let lines = wrapped(&text, (room / pen.measure("n", ink.size)) as usize);
    let mut y = inner.y + (inner.height - lines.len() as f64 * ink.line) / 2.0;
    for line in lines {
        pen.text(&line, Area::new(left, y, room, ink.line), ink);
        y += ink.line;
    }
}
