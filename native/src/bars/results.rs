//! The list under the field where the user types.

use super::{simple, tabs};
use crate::{
    canvas::Clip,
    geometry::Area,
    pen::{Ink, Pen, SIZE},
    scene::{Id, Role},
    suggest::{Found, Sign},
};

pub const ROW: f64 = 36.0;
const PADDING: f64 = 4.0;
/// Between two things of a line.
const SPACE: f64 = 8.0;
const HINT: f64 = 12.0;

/// Draws the list under `field`, and returns the place that it takes, with its shadow.
pub fn draw(pen: &mut Pen<'_>, field: Area, found: &[Found<'_>], current: usize) -> Area {
    let colors = pen.colors;
    let cell = pen.cell();
    let edge = PADDING + cell;
    let most = (0.6 * pen.height).min(440.0);
    let tall = if pen.is_smooth() {
        simple::results::ROW
    } else {
        ROW
    };
    let whole = found.len() as f64 * tall;
    let height = (whole + 2.0 * edge).min(most);
    let all = Area::new(field.x, field.bottom() + 4.0, field.width, height);
    let shadow = Area::new(
        all.x + 2.0 * cell,
        all.y + 2.0 * cell,
        all.width,
        all.height,
    );
    pen.rounded(shadow, colors.shade);
    pen.rounded_frame(all, colors.line_strong, colors.raised);
    let list = Area::new(
        all.x + edge,
        all.y + edge,
        all.width - 2.0 * edge,
        height - 2.0 * edge,
    );
    // The current line stays in sight.
    let scroll = ((current + 1) as f64 * tall - list.height).max(0.0);
    let former = pen.clip;
    pen.clip = Clip::sharp(pen.units.rect(list));
    for (index, item) in found.iter().enumerate() {
        let y = list.y + index as f64 * tall - scroll;
        row(
            pen,
            Area::new(list.x, y, list.width, tall),
            item,
            "",
            index,
            index == current,
        );
    }
    pen.clip = former;
    Area::new(
        all.x,
        all.y,
        all.width + 2.0 * cell,
        all.height + 2.0 * cell,
    )
}

/// A line of a list, here and in the palette. `typed` can stand out in it.
pub fn row(
    pen: &mut Pen<'_>,
    area: Area,
    item: &Found<'_>,
    typed: &str,
    index: usize,
    is_current: bool,
) {
    let id = Id::Result(index);
    if !is_current && pen.view.hover == Some(id) {
        pen.touched(area, pen.colors.hover);
    }
    if pen.is_smooth() {
        simple::results::row(pen, area, item, typed, is_current);
    } else {
        cells(pen, area, item, is_current);
    }
    let name = [&item.title, &item.detail, &item.hint]
        .into_iter()
        .filter(|text| !text.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    pen.part(id, area, Role::Option, name).is_selected = is_current;
}

fn cells(pen: &mut Pen<'_>, area: Area, item: &Found<'_>, is_current: bool) {
    let colors = pen.colors;
    if is_current {
        pen.fill(area, colors.lamp_soft);
        let light = Area::new(area.x, area.y, 2.0 * pen.cell(), area.height);
        pen.fill(light, colors.lamp_fill);
    }
    let color = if is_current {
        colors.ink
    } else {
        colors.ink_soft
    };
    let place = |x: f64, width: f64| Area::new(x, area.y, width, area.height);
    let mut left = area.x + SPACE;
    let mut right = area.right() - SPACE;
    // A part of this, whatever the icon and the hint take.
    let widest_detail = 0.6 * (right - left);
    let side = match item.sign {
        Sign::Tab(tab) => tabs::tab_icon_width(pen, tab),
        _ => pen.icon_side(),
    };
    let sign = place(left, side);
    match item.sign {
        Sign::Icon(icon) => pen.icon(icon, sign, color),
        Sign::Tab(tab) => tabs::tab_icon(pen, tab, sign, color),
        Sign::Bookmark(bookmark) => tabs::bookmark_icon(pen, bookmark, sign),
        // Only the simple style has them.
        Sign::Closed(_) | Sign::Group(_) => {}
    }
    left += side + SPACE;
    if !item.hint.is_empty() {
        let size = pen.measure(&item.hint, HINT);
        right -= size;
        let ink = Ink {
            size: HINT,
            ..pen.ink(colors.ink_soft)
        };
        pen.text(&item.hint, place(right, size), ink);
        right -= SPACE;
    }
    let detail = pen.measure(&item.detail, SIZE).min(widest_detail);
    let detail_room = if item.detail.is_empty() {
        0.0
    } else {
        detail + SPACE
    };
    let title = pen
        .measure(&item.title, SIZE)
        .min(right - left - detail_room);
    pen.shortened(&item.title, place(left, title), pen.ink(colors.ink));
    if !item.detail.is_empty() {
        let start = left + title + SPACE;
        let room = place(start, right - start);
        pen.shortened(&item.detail, room, pen.ink(colors.ink_soft));
    }
}
