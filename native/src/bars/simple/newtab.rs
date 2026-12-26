//! The page of a new tab: the sign of Brume, a place to search from, the bookmarks, and the groups of the last time.

use super::{RADIUS_LARGE, address, groups, icons};
use crate::{
    bars,
    canvas::Clip,
    column::Column,
    geometry::Area,
    pen::Pen,
    scene::{Id, Role},
    state::{Bookmark, Kept},
    theme::mixed,
};

/// Widest line of what is in the middle, and the least that is around it.
const WIDE: f64 = 900.0;
const SIDE: f64 = 32.0;
/// Between two parts, and between two cards.
const GAP: f64 = 34.0;
const BETWEEN: f64 = 12.0;
const LOGO: f64 = 64.0;
const SEARCH: f64 = 56.0;
/// Size of the letters in the search box.
pub const SEARCH_SIZE: f64 = 16.0;
const LINE: f64 = 20.0;
const CARD: (f64, f64) = (102.0, 98.0);
/// Of the groups of the last time: how many in a row, and what is around the text.
const KEPT: usize = 3;
const PADDING: f64 = 14.0;
/// Three titles, one under the other.
const TITLES: f64 = 3.0 * LINE + 2.0 * 4.0;

pub fn draw(pen: &mut Pen<'_>, page: Area) {
    let former = pen.clip;
    pen.clip = Clip::sharp(pen.units.rect(page));
    let strength = pen.strength;
    pen.strength *= 0.45;
    bars::newtab::coast(pen, page, 1);
    pen.strength = strength;
    let width = WIDE.min(page.width - 2.0 * SIDE);
    let middle = page.x + (page.width - width) / 2.0;
    let top = (0.07 * pen.height).clamp(24.0, 72.0);
    let start = page.y + top - pen.view.page_scroll.max(0.0);
    let search = Area::new(middle, start + LOGO - 8.0 + GAP, width, SEARCH);
    let mut end = search.bottom();
    // The list of results takes the place of the rest.
    if !pen.view.is_searching() {
        let logo = Area::new(middle, start, width, LOGO).middle(LOGO, LOGO);
        if let Some(picture) = pen.gallery.logo(pen.units.pixels(LOGO)) {
            pen.framed_picture(&picture, (logo.x, logo.y), 1, (None, false));
        }
        let room = Area::new(middle, end + GAP, width, 0.0);
        end = if pen.state.bookmarks.is_empty() {
            no_bookmarks(pen, room)
        } else {
            bookmarks(pen, room)
        };
        if !pen.state.tabs.kept.is_empty() {
            end = kept(pen, Area::new(middle, end + GAP, width, 0.0));
        }
    }
    address::search(pen, search);
    let whole = end - start + top + SIDE;
    pen.scrolls.page = pen
        .view
        .page_scroll
        .clamp(0.0, (whole - page.height).max(0.0));
    pen.clip = former;
}

/// Returns where what it names starts.
fn heading(pen: &mut Pen<'_>, key: &str, room: Area) -> f64 {
    let ink = pen.plain(pen.colors.ink).sized(15.0).weighing(600);
    let name = pen.texts.get(key);
    pen.text(&name, Area::new(room.x, room.y, room.width, LINE), ink);
    room.y + LINE + BETWEEN
}

/// The box of something to click on. It is a little darker under the mouse.
fn card(pen: &mut Pen<'_>, area: Area, is_over: bool) {
    let share = if is_over { 0.06 } else { 0.0 };
    let color = mixed(pen.colors.inside, pen.colors.ink, share);
    pen.round(area, RADIUS_LARGE, color);
    pen.ring(area, RADIUS_LARGE, pen.line(), pen.colors.line);
}

fn bookmarks(pen: &mut Pen<'_>, room: Area) -> f64 {
    let top = heading(pen, "newtab.bookmarks", room);
    let list = &pen.state.bookmarks;
    let (width, height) = CARD;
    let fit = ((room.width + BETWEEN) / (width + BETWEEN))
        .floor()
        .max(1.0) as usize;
    for (place, bookmark) in list.iter().enumerate() {
        let (column, row) = ((place % fit) as f64, (place / fit) as f64);
        let x = room.x + column * (width + BETWEEN);
        let y = top + row * (height + BETWEEN);
        tile(pen, bookmark, Area::new(x, y, width, height));
    }
    top + list.len().div_ceil(fit) as f64 * (height + BETWEEN) - BETWEEN
}

fn tile(pen: &mut Pen<'_>, bookmark: &Bookmark, area: Area) {
    let id = Id::OpenBookmark(bookmark.id);
    card(pen, area, pen.view.hover == Some(id));
    let side = icons::CARD.site;
    let top = area.y + (area.height - side - BETWEEN - LINE) / 2.0;
    let place = Area::new(area.x, top, area.width, side);
    let name = bookmark.icon.as_deref();
    icons::kept(pen, name, &bookmark.title, place, icons::CARD);
    let ink = pen.plain(pen.colors.ink).sized(13.0);
    let title = pen.fitting(&bookmark.title, area.width - 16.0, ink);
    let width = pen.width(&title, ink);
    let line = Area::new(area.x, place.bottom() + BETWEEN, area.width, LINE);
    pen.text(&title, line.middle(width, LINE), ink);
    pen.part(id, area, Role::Button, bookmark.title.clone());
}

fn no_bookmarks(pen: &mut Pen<'_>, room: Area) -> f64 {
    let ink = pen.plain(pen.colors.ink);
    let text = pen.texts.get("bookmark.empty");
    let lines = pen.wrapped(&text, room.width - 40.0, ink);
    let height = lines.len() as f64 * 22.0 + 10.0 + 34.0 + 2.0 * PADDING;
    let area = Area::new(room.x, room.y, room.width, height);
    card(pen, area, false);
    let mut y = area.y + PADDING;
    for line in &lines {
        pen.text(
            line,
            Area::new(area.x + 20.0, y, area.width - 40.0, 22.0),
            ink,
        );
        y += 22.0;
    }
    let name = pen.texts.get("action.moving");
    super::key(pen, Id::Moving, (area.x + 20.0, y + 10.0), &name);
    area.bottom()
}

fn kept(pen: &mut Pen<'_>, room: Area) -> f64 {
    let top = heading(pen, "newtab.resume", room);
    let width = (room.width - BETWEEN * (KEPT - 1) as f64) / KEPT as f64;
    let height = 2.0 * PADDING + TITLES + BETWEEN + 32.0;
    let list = &pen.state.tabs.kept;
    for (index, group) in list.iter().enumerate() {
        let (column, row) = ((index % KEPT) as f64, (index / KEPT) as f64);
        let x = room.x + column * (width + BETWEEN);
        let y = top + row * (height + BETWEEN);
        former_group(pen, index, group, Area::new(x, y, width, height));
    }
    top + list.len().div_ceil(KEPT) as f64 * (height + BETWEEN) - BETWEEN
}

fn former_group(pen: &mut Pen<'_>, index: usize, group: &Kept, area: Area) {
    let id = Id::Column(Column::Resume(index));
    card(pen, area, pen.view.hover == Some(id));
    let (x, room) = (area.x + PADDING, area.width - 2.0 * PADDING);
    let ink = pen.plain(pen.colors.ink);
    for (place, title) in (0..).zip(&group.titles) {
        let y = area.y + PADDING + f64::from(place) * (LINE + 4.0);
        let title = pen.fitting(title, room, ink);
        pen.text(&title, Area::new(x, y, room, LINE), ink);
    }
    let y = area.bottom() - PADDING - 32.0;
    let start = groups::label(pen, &group.name, group.colour, x, y) + 9.0;
    let count = pen.texts.count("group.count", group.count);
    let place = Area::new(start, y, area.right() - PADDING - start, 32.0);
    pen.text(&count, place, pen.plain(pen.colors.ink_soft));
    pen.part(id, area, Role::Button, format!("{}, {count}", group.name));
}
