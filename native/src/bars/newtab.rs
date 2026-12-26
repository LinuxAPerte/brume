//! The page of a new tab: the coast, a place to search from, and the bookmarks.

use super::{Look, icon_button, tabs};
use crate::{
    art::icons,
    canvas::Clip,
    geometry::Area,
    pen::{Ink, LINE, Pen, SIZE, width},
    scene::{Id, Role},
    state::Bookmark,
};

/// Widest line of what is in the middle.
const WIDE: f64 = 600.0;
const GAP: f64 = 28.0;
const SIDE: f64 = 32.0;
pub const SEARCH: f64 = 52.0;
/// Size of the letters in the search box.
pub const SEARCH_SIZE: f64 = 15.0;
const ROW: f64 = 36.0;
const HOST: f64 = 12.0;
/// Width of a group of bookmarks when there are several, and what is around it.
const GROUP: f64 = 288.0;
const GROUP_GAP: f64 = 24.0;
const GROUP_PADDING: f64 = 6.0;
const HEADING: f64 = 30.0;

pub fn draw(pen: &mut Pen<'_>, page: Area) {
    let former = pen.clip;
    pen.clip = Clip::sharp(pen.units.rect(page));
    coast(pen, page, if pen.height <= 640.0 { 1 } else { 2 });
    let top = (0.09 * pen.height).clamp(16.0, 120.0);
    let top = (top / 2.0).round() * 2.0;
    let inner = page.width - 2.0 * SIDE;
    // The bookmarks are first measured, to know how far they can go up.
    let head = 56.0 * pen.cell() + GAP + SEARCH + GAP;
    let whole = top + head + bookmarks_height(pen, inner) + SIDE;
    let most = (whole - page.height).max(0.0);
    pen.scrolls.page = pen.view.page_scroll.clamp(0.0, most);
    let y = page.y + top - pen.scrolls.page;
    // The list of results takes the place of the rest.
    let is_searching = pen.view.is_searching();
    let line = centered(pen, page, WIDE.min(inner));
    if !is_searching {
        welcome(pen, Area::new(line.x, y, line.width, 56.0 * pen.cell()));
    }
    let y = y + 56.0 * pen.cell() + GAP;
    search(pen, Area::new(line.x, y, line.width, SEARCH));
    if !is_searching {
        bookmarks(pen, page, y + SEARCH + GAP);
    }
    pen.clip = former;
}

/// In the middle of the page, from a whole cell.
fn centered(pen: &Pen<'_>, page: Area, width: f64) -> Area {
    let cell = pen.cell();
    let middle = (page.width / 2.0 / cell).floor() * cell;
    Area::new(page.x + middle - width / 2.0, page.y, width, page.height)
}

/// Each pixel of a stroke is two cells wide.
fn stroke(pen: &mut Pen<'_>, name: &str, x: f64, y: f64) {
    let drawing = pen.gallery.stroke(name);
    let picture = if pen.view.moves() {
        let (picture, next) = drawing.at(pen.view.now);
        pen.wake_in(next);
        picture
    } else {
        &drawing.still
    };
    pen.picture(picture, x, y, pen.units.cell * 2);
}

/// The hills at the bottom. Each of their pixels is a square of `cells`.
pub(super) fn coast(pen: &mut Pen<'_>, page: Area, cells: i32) {
    let pixel = f64::from(cells) * pen.cell();
    let hills = pen.gallery.hills(pen.colors.is_dark);
    let size = f64::from(hills.width) * pixel;
    let mut x = page.x + ((page.width - size) / 2.0 / pixel).floor() * pixel;
    while x > page.x {
        x -= size;
    }
    let top = page.bottom() - f64::from(hills.height) * pixel;
    while x < page.right() {
        pen.picture(&hills, x, top, pen.units.cell * cells);
        x += size;
    }
}

fn welcome(pen: &mut Pen<'_>, area: Area) {
    let cell = pen.cell();
    stroke(pen, "trait-idle", area.x, area.y);
    // The stroke does not fill the end of its drawing.
    let left = area.x + (72.0 - 8.0) * cell + 20.0;
    let top = area.bottom() - 82.0;
    let room = area.right() - left;
    let title = Ink {
        weight: crate::fonts::TITLE,
        size: 22.0 * cell,
        line: 48.0,
        ..pen.ink(pen.colors.ink)
    };
    pen.text(
        "Brume",
        Area::new(left - 2.0 * cell, top, room, 48.0),
        title,
    );
    let text = pen.texts.get("tab.welcome");
    let place = Area::new(left, top + 48.0, room, LINE);
    pen.text(&text, place, pen.ink(pen.colors.ink_soft));
}

fn search(pen: &mut Pen<'_>, area: Area) {
    let cell = pen.cell();
    let colors = pen.colors;
    let shadow = Area::new(
        area.x + 2.0 * cell,
        area.y + 2.0 * cell,
        area.width,
        area.height,
    );
    pen.rounded(shadow, colors.shade);
    let is_typing = pen.view.typing.is_some();
    let border = if is_typing {
        colors.lamp
    } else {
        colors.line_strong
    };
    pen.rounded_frame(area, border, colors.raised);
    let side = 12.0 * cell;
    let left = area.x + cell + 12.0;
    let sign = Ink {
        weight: crate::fonts::TITLE,
        size: 11.0 * cell,
        line: 28.0,
        ..pen.ink(colors.lamp)
    };
    let sign_width = 7.0 * cell;
    let place = Area::new(
        left + (side - sign_width) / 2.0,
        area.y,
        sign_width + cell,
        area.height,
    );
    pen.text("›", place, sign);
    let start = left + side + 4.0;
    let field = Area::new(
        start,
        area.y + 4.0,
        area.right() - cell - 14.0 - start,
        44.0,
    );
    pen.field = Some(area);
    let name = pen.texts.get("address.placeholder");
    if !is_typing {
        let ink = Ink {
            size: SEARCH_SIZE,
            line: 44.0,
            ..pen.ink(colors.ink_soft)
        };
        let place = Area::new(field.x + 6.0, field.y, field.width - 12.0, field.height);
        pen.text(&name, place, ink);
    }
    pen.part(Id::Search, field, Role::Field, name);
}

/// The bookmarks of each folder that has some. Those without a folder come first.
fn groups<'a>(pen: &Pen<'a>) -> Vec<(&'a str, Vec<&'a Bookmark>)> {
    let mut groups: Vec<(&str, Vec<&Bookmark>)> = vec![("", Vec::new())];
    for bookmark in &pen.state.bookmarks {
        let known = groups
            .iter()
            .position(|(folder, _)| *folder == bookmark.folder);
        let index = known.unwrap_or_else(|| {
            groups.push((&bookmark.folder, Vec::new()));
            groups.len() - 1
        });
        groups[index].1.push(bookmark);
    }
    groups.retain(|(_, items)| !items.is_empty());
    groups
}

/// How many groups there are in a row, and the width of each one.
fn columns(count: usize, inner: f64) -> (usize, f64) {
    let room = inner.min(912.0);
    if count == 1 {
        return (1, inner.min(WIDE));
    }
    let fit = ((room + GROUP_GAP) / (GROUP + GROUP_GAP)).floor() as usize;
    match fit {
        0 => (1, room.clamp(240.0, GROUP)),
        fit => (fit.min(count), GROUP),
    }
}

fn group_height(pen: &Pen<'_>, (folder, items): &(&str, Vec<&Bookmark>), count: usize) -> f64 {
    let is_named = !folder.is_empty() || count > 1;
    let rows = if count == 1 {
        items.len().div_ceil(2)
    } else {
        items.len()
    };
    let heading = if is_named { HEADING } else { 0.0 };
    2.0 * (pen.cell() + GROUP_PADDING) + heading + rows as f64 * ROW
}

fn bookmarks_height(pen: &Pen<'_>, inner: f64) -> f64 {
    let groups = groups(pen);
    if groups.is_empty() {
        return 50.0 * pen.cell() + 24.0;
    }
    let (per_row, _) = columns(groups.len(), inner);
    let rows = groups.chunks(per_row).map(|row| {
        let heights = row
            .iter()
            .map(|group| group_height(pen, group, groups.len()));
        heights.fold(0.0, f64::max)
    });
    rows.map(|height| height + GROUP_GAP).sum::<f64>() - GROUP_GAP
}

fn bookmarks(pen: &mut Pen<'_>, page: Area, top: f64) {
    let inner = page.width - 2.0 * SIDE;
    let groups = groups(pen);
    if groups.is_empty() {
        let line = centered(pen, page, WIDE.min(inner));
        return no_bookmarks(pen, Area::new(line.x, top, line.width, 0.0));
    }
    let count = groups.len();
    let (per_row, size) = columns(count, inner);
    let all = size * per_row as f64 + GROUP_GAP * (per_row - 1) as f64;
    let line = centered(pen, page, all);
    let mut y = top;
    for row in groups.chunks(per_row) {
        let mut highest: f64 = 0.0;
        for (index, group) in row.iter().enumerate() {
            let height = group_height(pen, group, count);
            let x = line.x + index as f64 * (size + GROUP_GAP);
            draw_group(pen, Area::new(x, y, size, height), group, count);
            highest = highest.max(height);
        }
        y += highest + GROUP_GAP;
    }
}

fn draw_group(
    pen: &mut Pen<'_>,
    area: Area,
    (folder, items): &(&str, Vec<&Bookmark>),
    count: usize,
) {
    let colors = pen.colors;
    pen.rounded_frame(area, colors.line, colors.raised);
    let edge = pen.cell() + GROUP_PADDING;
    let (left, room) = (area.x + edge, area.width - 2.0 * edge);
    let mut y = area.y + edge;
    if !folder.is_empty() || count > 1 {
        let name = if folder.is_empty() {
            pen.texts.get("bookmark.list")
        } else {
            (*folder).to_owned()
        };
        let ink = Ink {
            weight: 650,
            size: HOST,
            ..pen.ink(colors.ink_soft)
        };
        pen.text(
            &name,
            Area::new(left + 8.0, y + 4.0, room - 16.0, LINE),
            ink,
        );
        y += HEADING;
    }
    let per_row = if count == 1 { 2 } else { 1 };
    let size = if count == 1 { (room - 8.0) / 2.0 } else { room };
    for (index, bookmark) in items.iter().enumerate() {
        let x = left + (index % per_row) as f64 * (size + 8.0);
        let y = y + (index / per_row) as f64 * ROW;
        row(pen, Area::new(x, y, size, ROW), bookmark);
    }
}

fn row(pen: &mut Pen<'_>, area: Area, bookmark: &Bookmark) {
    let colors = pen.colors;
    let (id, menu) = (Id::OpenBookmark(bookmark.id), Id::BookmarkMenu(bookmark.id));
    let hover = pen.view.hover;
    let is_hovered = hover == Some(id) || hover == Some(menu);
    if is_hovered {
        pen.fill(area, colors.hover);
    }
    let side = pen.icon_side();
    let icon = Area::new(area.x + 4.0, area.y, side, area.height);
    tabs::bookmark_icon(pen, bookmark, icon);
    let left = icon.right() + 6.0;
    let right = area.right() - if is_hovered { 40.0 } else { 8.0 };
    let title = width(&bookmark.title, SIZE).min(right - left);
    let place = |x: f64, width: f64| Area::new(x, area.y, width, area.height);
    pen.shortened(&bookmark.title, place(left, title), pen.ink(colors.ink));
    let start = left + title + 6.0;
    if start < right {
        let host = super::address::host_of(&bookmark.url);
        let host = host.strip_prefix("www.").unwrap_or(&host);
        let ink = Ink {
            size: HOST,
            ..pen.ink(colors.ink_soft)
        };
        pen.shortened(host, place(start, right - start), ink);
    }
    pen.part(id, area, Role::Button, bookmark.title.clone());
    if is_hovered {
        let button = Area::new(area.right() - 38.0, area.y + 2.0, 36.0, 32.0);
        let name = pen.texts.get("bookmark.menu");
        let name = name.replace("{title}", &bookmark.title);
        icon_button(pen, menu, button, &icons::DOTS_THREE, name, Look::default());
    }
}

fn no_bookmarks(pen: &mut Pen<'_>, area: Area) {
    let colors = pen.colors;
    let cell = pen.cell();
    let edge = cell + 12.0;
    let signet = (52.0 * cell, 48.0 * cell);
    let left = area.x + edge + signet.0 + 20.0;
    let room = area.right() - cell - 20.0 - left;
    let text = pen.texts.get("bookmark.empty");
    let lines = wrapped(&text, (room / width("n", SIZE)) as usize);
    let block = lines.len() as f64 * 22.0 + 10.0 + ROW;
    let height = signet.1.max(block);
    let all = Area::new(area.x, area.y, area.width, height + 2.0 * edge);
    pen.rounded_frame(all, colors.line, colors.raised);
    let bottom = all.bottom() - edge;
    stroke(pen, "trait-signet", area.x + edge, bottom - signet.1);
    let mut y = bottom - block;
    for line in lines {
        pen.text(&line, Area::new(left, y, room, 22.0), pen.ink(colors.ink));
        y += 22.0;
    }
    let name = pen.texts.get("action.moving");
    let size = width(&name, SIZE) + 28.0 + 2.0 * cell;
    let button = Area::new(left, y + 10.0, size.min(room), ROW);
    key(pen, Id::Moving, button, name, 14.0);
}

/// A key of an old keyboard: its lower edge goes in when it is pressed.
pub(super) fn key(pen: &mut Pen<'_>, id: Id, area: Area, name: String, padding: f64) {
    let colors = pen.colors;
    let cell = pen.cell();
    pen.framed(area, colors.line_strong, colors.raised);
    let is_pressed = pen.view.pressed == Some(id) && pen.view.hover == Some(id);
    let behind = pen.behind(id, false);
    let inside = Area::new(
        area.x + cell,
        area.y + cell,
        area.width - 2.0 * cell,
        area.height - 2.0 * cell,
    );
    if let Some(color) = behind {
        pen.fill(inside, color);
    }
    let edge = if is_pressed {
        inside.y
    } else {
        inside.bottom() - cell
    };
    pen.fill(
        Area::new(inside.x, edge, inside.width, cell),
        colors.key_edge,
    );
    let ink = Ink {
        weight: 600,
        ..pen.ink(colors.ink)
    };
    let shift = if is_pressed { 1.0 } else { -1.0 };
    let left = area.x + cell + padding;
    let place = Area::new(
        left,
        area.y + shift,
        area.right() - cell - padding - left,
        area.height,
    );
    pen.text(&name, place, ink);
    pen.part(id, area, Role::Button, name);
}

/// Cuts a text between its words, in lines of at most `letters`. Only a longer word is cut itself.
pub(super) fn wrapped(text: &str, letters: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for mut word in text.split(' ') {
        while let Some((end, _)) = word.char_indices().nth(letters) {
            lines.push(word[..end].to_owned());
            word = &word[end..];
        }
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= letters => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}
