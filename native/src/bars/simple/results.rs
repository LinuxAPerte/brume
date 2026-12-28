//! A line of a list where the user looks for something: under the address, and in the palette.

use super::{groups, icons};
use crate::{
    brush::SIZE,
    geometry::Area,
    pen::{Ink, Pen},
    suggest::{self, Found, Sign},
};

/// Height of a line, and of one that says under its title where it is.
pub const ROW: f64 = 40.0;
pub const TALL_ROW: f64 = 52.0;
const RADIUS: f64 = 9.0;
const PADDING: f64 = 12.0;
/// Between the icon and the title, and the same in a tall line, where the icon has more room.
const SPACE: f64 = 12.0;
const TALL_SPACE: f64 = 18.0;
const ICON: f64 = 20.0;
/// Of the two texts of a tall line.
const LINE: f64 = 19.0;
const PLACE: f64 = 12.75;
const HINT: f64 = 12.0;

/// `typed` stands out in the title of a tab or of a bookmark.
pub fn row(pen: &mut Pen<'_>, area: Area, item: &Found<'_>, typed: &str, is_current: bool) {
    let colors = pen.colors;
    let (ink, soft) = if is_current {
        pen.round(area, RADIUS, colors.lamp_fill);
        (colors.on_lamp, colors.on_lamp)
    } else {
        (colors.ink, colors.ink_soft)
    };
    let is_tall = area.height > ROW;
    let sign = Area::new(area.x + PADDING, area.y, ICON, area.height);
    match item.sign {
        Sign::Icon(icon) => pen.symbol(icon.symbol, sign, ICON, soft),
        Sign::Tab(tab) => icons::tab(pen, tab, sign, icons::ROW, soft),
        Sign::Bookmark(bookmark) => {
            let name = bookmark.icon.as_deref();
            icons::kept(pen, name, &bookmark.title, sign, icons::ROW);
        }
        Sign::Closed(closed) => {
            icons::kept(pen, closed.icon.as_deref(), &item.title, sign, icons::ROW);
        }
        Sign::Group(colour) => groups::dot(pen, colour, sign),
    }
    let left = sign.right() + if is_tall { TALL_SPACE } else { SPACE };
    let mut right = area.right() - PADDING;
    if !item.hint.is_empty() {
        let ink = pen.plain(soft).sized(HINT);
        let wide = pen.width(&item.hint, ink);
        right -= wide;
        pen.text(&item.hint, Area::new(right, area.y, wide, area.height), ink);
        right -= SPACE;
    }
    let ink = Ink {
        line: LINE,
        ..pen.plain(ink)
    };
    let strength = pen.strength;
    if is_tall {
        let top = area.y + (area.height - 2.0 * LINE) / 2.0;
        title(
            pen,
            Area::new(left, top, right - left, LINE),
            item,
            typed,
            ink,
        );
        if is_current {
            pen.strength *= 0.75;
        }
        let soft = Ink {
            line: LINE,
            ..pen.plain(soft).sized(PLACE)
        };
        let place = Area::new(left, top + LINE, right - left, LINE);
        let text = pen.fitting(&item.detail, place.width, soft);
        pen.text(&text, place, soft);
    } else {
        let room = Area::new(left, area.y, right - left, area.height);
        let soft = pen.plain(soft).sized(SIZE);
        // The title gives its place first: a site is better recognised whole.
        let widest = pen.width(&item.detail, soft).min(0.6 * room.width);
        let least = if widest > 0.0 { widest + SPACE } else { 0.0 };
        let wide = title(
            pen,
            Area {
                width: room.width - least,
                ..room
            },
            item,
            typed,
            ink,
        );
        let start = room.x + wide + SPACE;
        let rest = Area::new(start, room.y, room.right() - start, room.height);
        let text = pen.fitting(&item.detail, rest.width, soft);
        pen.text(&text, rest, soft);
    }
    pen.strength = strength;
}

/// Returns its width.
fn title(pen: &mut Pen<'_>, area: Area, item: &Found<'_>, typed: &str, ink: Ink) -> f64 {
    let shown = pen.fitting(&item.title, area.width, ink);
    let marked = match item.sign {
        Sign::Icon(_) => 0..0,
        _ => suggest::marked(&shown, typed),
    };
    let mut x = area.x;
    for (part, ink) in [
        (&shown[..marked.start], ink),
        (&shown[marked.clone()], ink.weighing(700)),
        (&shown[marked.end..], ink),
    ] {
        let wide = pen.width(part, ink);
        pen.text(part, Area::new(x, area.y, wide, area.height), ink);
        x += wide;
    }
    x - area.x
}
