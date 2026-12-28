//! The list of a folded group, next to the narrow column or under its tag: its tabs, and what one of them looks like.

use super::{Look, button, column::TAB, groups::label, look_at, row};
use crate::{
    art::icons::symbols,
    bars::address::title_of,
    bars::controls::{frame, scroll_mark},
    canvas::Clip,
    geometry::Area,
    group_list::{GroupList, InList},
    pen::Pen,
    scene::Id,
    state::Tab,
};

const WIDE: f64 = 640.0;
const PADDING: f64 = 12.0;
const HEAD: f64 = 32.0;
const GAP: f64 = 6.0;
/// Of the list of the tabs, and between it and the picture.
const LIST: f64 = 318.0;
const BETWEEN: f64 = 14.0;
const TALLEST: f64 = 340.0;
/// The room that it keeps under its top, at the bottom of the window.
const LOWEST: f64 = 420.0;

/// Returns the place that it takes.
pub fn draw(pen: &mut Pen<'_>, list: &GroupList) -> Option<Area> {
    let state = pen.state;
    let group = state.tabs.groups.iter().find(|one| one.id == list.group)?;
    let tabs: Vec<&Tab> = state.tabs.in_group(Some(group.id)).collect();
    let shown = list.shown(state)?;

    let edge = PADDING + pen.edge();
    let line = state.settings.tab_height.max(TAB - 8.0);
    let whole = line * tabs.len() as f64;
    let body = whole.min(TALLEST).max(look_at::card_height(shown));
    let width = WIDE.min(pen.width - 16.0);
    let place = |length: i32| f64::from(length) / pen.units.scale;
    let all = Area::new(
        (place(list.place.0) + 8.0)
            .min(pen.width - width - 20.0)
            .max(8.0),
        place(list.place.1).min(pen.height - LOWEST).max(0.0),
        width,
        2.0 * edge + HEAD + GAP + body,
    );
    let taken = frame(pen, all, Id::InList(InList::Frame));
    let inside = all.inside(edge);

    let end = label(pen, &group.name, group.colour, inside.x + 4.0, inside.y);
    let count = pen.texts.count("group.count", tabs.len() as u64);
    let soft = pen.plain(pen.colors.ink_soft).sized(12.5);
    let wide = pen.width(&count, soft);
    pen.text(&count, Area::new(end + 8.0, inside.y, wide, HEAD), soft);
    let look = Look::new(pen.colors.ink_soft);
    let mut x = inside.right();
    for (part, symbol, name) in [
        (InList::Edit, &symbols::DOTS_THREE, "group.edit"),
        (InList::Add, &symbols::PLUS, "group.add"),
    ] {
        x -= HEAD;
        let area = Area::new(x, inside.y, HEAD, HEAD);
        let name = pen.texts.get(name);
        button(pen, Id::InList(part), area, symbol, name, look);
        x -= 8.0;
    }

    let top = inside.y + HEAD + GAP;
    let seen = Area::new(inside.x, top, LIST.min(inside.width), whole.min(TALLEST));
    let scroll = list.scroll.clamp(0.0, whole - seen.height);
    pen.scrolls.panel = scroll;
    let former = pen.clip;
    pen.clip = Clip::sharp(pen.units.rect(seen));
    let mut y = top - scroll;
    for tab in &tabs {
        row::wide(pen, tab, Area::new(seen.x, y, seen.width, line));
        y += line;
    }
    pen.clip = former;
    let side = Area::new(seen.right() + 4.0, top, 3.0, seen.height);
    scroll_mark(pen, side, seen.height, whole, scroll);

    let left = seen.right() + BETWEEN;
    if inside.right() - left >= LIST / 2.0 {
        let tile = look_at::tile(left, top, inside.right() - left);
        look_at::figure(pen, tile, shown, &title_of(shown, pen.texts));
    }
    Some(taken)
}
