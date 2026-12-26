//! The bar of a bubble: a page whose wire to the network is cut before the user gives it anything.

use super::newtab::key;
use crate::{
    art::icons,
    geometry::Area,
    pen::{Ink, LINE, Pen, SIZE},
    scene::{Id, Role},
    state::Bubble,
};

const LEAST: f64 = 48.0;
const LEFT: f64 = 14.0;
const RIGHT: f64 = 10.0;
/// Between the icon, the text, the wire and the button.
const SPACE: f64 = 10.0;
const BUTTON: f64 = 28.0;
const PADDING: f64 = 8.0;
/// Cells of each half of the wire, in one piece and cut.
const WHOLE: f64 = 16.0;
const CUT: f64 = 10.0;
/// How far the ends of a cut wire hang, in cells.
const HANGS: (f64, f64) = (3.0, 2.0);

/// A page can try the same host again and again.
fn detail(bubble: &Bubble, pen: &Pen<'_>) -> String {
    let texts = pen.texts;
    if !bubble.cut {
        return texts.get("bubble.open-detail");
    }
    if bubble.refused.is_empty() {
        return texts.get("bubble.cut-detail");
    }
    let total = bubble.refused.iter().map(|(_, count)| count).sum();
    let names = bubble.refused.iter().map(|(host, _)| host.as_str());
    let mut names: Vec<&str> = names.take(3).collect();
    if bubble.refused.len() > names.len() {
        names.push("…");
    }
    let text = texts.count("bubble.refused", total);
    text.replace("{hosts}", &names.join(", "))
}

/// Draws the bar at the top of `place`, and returns the height that it takes.
pub fn draw(pen: &mut Pen<'_>, place: Area, bubble: &Bubble) -> f64 {
    let colors = pen.colors;
    let cell = pen.cell();
    let height = LEAST.max(2.0 * LINE + 12.0);
    let area = Area::new(place.x, place.y, place.width, height);
    pen.fill(
        area,
        if bubble.cut {
            colors.lamp_soft
        } else {
            colors.mist
        },
    );
    let line = Area::new(place.x, area.bottom(), place.width, cell);
    pen.fill(line, colors.line);

    let mut right = area.right() - RIGHT;
    if !bubble.cut {
        let name = pen.texts.get("bubble.cut-now");
        let size = pen.measure(&name, SIZE) + 2.0 * (PADDING + cell);
        let top = area.y + (height - BUTTON) / 2.0;
        let place = Area::new(right - size, top, size, BUTTON);
        key(pen, Id::CutWire, place, name, PADDING);
        right = place.x - SPACE;
    }
    let half = if bubble.cut { CUT } else { WHOLE };
    let wire = 2.0 * half * cell + pen.icon_side();
    draw_wire(
        pen,
        Area::new(right - wire, area.y, wire, height),
        half,
        bubble.cut,
    );

    let side = pen.icon_side();
    let icon = Area::new(area.x + LEFT, area.y, side, height);
    pen.icon(&icons::BUBBLE, icon, colors.ink);
    let left = icon.right() + SPACE;
    let room = (right - wire - SPACE - left).max(0.0);
    let title = pen.texts.get(if bubble.cut {
        "bubble.cut"
    } else {
        "bubble.open"
    });
    let more = detail(bubble, pen);
    let top = area.y + (height - 2.0 * LINE) / 2.0;
    let strong = Ink {
        weight: 650,
        ..pen.ink(colors.ink)
    };
    pen.text(&title, Area::new(left, top, room, LINE), strong);
    let weak = pen.ink(colors.ink_soft);
    pen.shortened(&more, Area::new(left, top + LINE, room, LINE), weak);
    let place = Area::new(left, area.y, room, height);
    pen.part(Id::Bubble, place, Role::Status, format!("{title}. {more}"));
    height + cell
}

/// The wire from the page to the network, in one piece or in two.
fn draw_wire(pen: &mut Pen<'_>, area: Area, half: f64, is_cut: bool) {
    let colors = pen.colors;
    let cell = pen.cell();
    let side = pen.icon_side();
    let long = half * cell;
    let top = area.y + ((area.height - cell) / 2.0 / cell).round() * cell;
    let middle = Area::new(area.x + long, area.y, side, area.height);
    if is_cut {
        let (away, down) = (HANGS.0 * cell, HANGS.1 * cell);
        for x in [area.x - away, middle.right() + away] {
            pen.fill(Area::new(x, top + down, long, cell), colors.ink_soft);
        }
        pen.icon(&icons::SCISSORS, middle, colors.ink);
        return;
    }
    // The light runs towards the network, one step after the other.
    let step = if pen.view.moves() { pen.beat() } else { 0 };
    for start in [area.x, middle.right()] {
        pen.fill(Area::new(start, top, long, cell), colors.lamp_strong);
        for cells in 0..half as u32 {
            if (cells + 8 - 2 * step) % 8 < 4 {
                let x = start + f64::from(cells) * cell;
                pen.fill(Area::new(x, top, cell, cell), colors.ink);
            }
        }
    }
    pen.icon(&icons::PLUG, middle, colors.ink);
}
