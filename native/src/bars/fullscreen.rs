//! What tells who fills the screen and how to leave it, above the page: without it, a page could draw a false address
//! bar.

use super::newtab::wrapped;
use crate::{
    geometry::Area,
    pen::{Ink, LINE, Pen, SIZE},
    scene::{Id, Role},
};

const TOP: f64 = 32.0;
/// Between the box and the edges.
const EDGE: f64 = 24.0;
const PADDING: (f64, f64) = (20.0, 12.0);

/// Draws the notice, and returns the place that it takes, with its shadow.
pub fn draw(pen: &mut Pen<'_>) -> Option<Area> {
    let notice = pen.state.window.notice.as_ref()?;
    let text = match &notice.site {
        Some(site) => pen.texts.get("fullscreen.site").replace("{site}", site),
        None if notice.by_page => pen.texts.get("fullscreen.page"),
        None => pen.texts.get("fullscreen.user"),
    };
    let cell = pen.cell();
    let around = 2.0 * (PADDING.0 + cell);
    let letters = ((pen.width - 2.0 * EDGE - around) / pen.letter(SIZE)) as usize;
    // The whole name of the site: its end matters the most.
    let lines = wrapped(&text, letters.max(1));
    let longest = lines.iter().map(|line| pen.measure(line, SIZE));
    let wide = ((longest.fold(0.0, f64::max) + around) / cell).ceil() * cell;
    let height = lines.len() as f64 * LINE + 2.0 * (PADDING.1 + cell);
    let sharp = |length: f64| (length / cell).floor() * cell;
    let all = Area::new(sharp((pen.width - wide) / 2.0), sharp(TOP), wide, height);
    let shadow = Area::new(all.x + 2.0 * cell, all.y + 2.0 * cell, wide, height);
    pen.rounded(shadow, pen.colors.shade);
    pen.rounded_frame(all, pen.colors.line_strong, pen.colors.raised);
    let ink = Ink {
        weight: 550,
        ..pen.ink(pen.colors.ink)
    };
    let mut y = all.y + PADDING.1 + cell;
    for line in &lines {
        let size = pen.measure(line, SIZE);
        let left = all.x + (wide - size) / 2.0;
        pen.text(line, Area::new(left, y, size, LINE), ink);
        y += LINE;
    }
    pen.part(Id::Fullscreen, all, Role::Status, text);
    Some(all.around(shadow))
}
