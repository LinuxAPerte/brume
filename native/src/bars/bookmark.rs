//! The form of a bookmark, under its star or in the middle of the page.

use super::{
    BAR, Look,
    controls::{CONTROL, Written, button, button_width, field},
    icon_button,
};
use crate::{
    art::icons,
    bookmark::{Entry, Folders, Form, has_folders},
    canvas::Clip,
    fonts::TITLE,
    geometry::Area,
    pen::{Ink, LINE, Pen, SIZE},
    scene::{Id, Role},
};

/// Width under the star, and in the middle of the page.
const DOCKED: f64 = 384.0;
const CENTRED: f64 = 440.0;
const PADDING: f64 = 16.0;
/// Between two parts.
const GAP: f64 = 12.0;
const TITLE_LINE: f64 = 28.0;
/// Between a field and its name.
const UNDER: f64 = 4.0;
/// Between the box and the edge of the window.
const EDGE: f64 = 8.0;
/// The button of a field, which shows what can be written in it.
const ARROW: f64 = 32.0;
/// A line of the list of the folders, and how many are shown.
const ROW: f64 = 32.0;
const MOST: usize = 5;

/// Draws the form, and returns the place that it takes, with its shadow. `page` is under it.
pub fn draw(pen: &mut Pen<'_>, form: &Form, page: Area) -> Area {
    let cell = pen.cell();
    let edge = PADDING + cell;
    // Without its star, in the full screen or for a bookmark of a list, it is in the middle.
    let anchor = pen.field.filter(|_| form.chosen.is_none());
    let wide = if anchor.is_some() { DOCKED } else { CENTRED };
    let wide = wide.min(pen.width - 2.0 * EDGE);
    let inside = wide - 2.0 * edge;
    let entry = LINE + UNDER + CONTROL;
    let height = 2.0 * edge + TITLE_LINE + 3.0 * (GAP + entry) + GAP + CONTROL;

    let sharp = |length: f64| (length / cell).floor() * cell;
    let (left, top) = match anchor {
        Some(field) => (field.right() - wide, field.y + (field.height + BAR) / 2.0),
        None => (
            (page.x + (page.width - wide) / 2.0).min(pen.width - wide - EDGE),
            0.22 * pen.height,
        ),
    };
    let top = top.min(pen.height - height - EDGE).max(0.0);
    let all = Area::new(sharp(left.max(EDGE)), sharp(top), wide, height);
    let shadow = Area::new(all.x + 2.0 * cell, all.y + 2.0 * cell, wide, height);
    let colors = pen.colors;
    pen.rounded(shadow, colors.shade);
    pen.rounded_frame(all, colors.line_strong, colors.raised);
    pen.part(Id::FormFrame, all, Role::None, String::new());

    let (left, mut y) = (all.x + edge, all.y + edge);
    let title = Ink {
        weight: TITLE,
        size: 11.0 * cell,
        line: TITLE_LINE,
        ..pen.ink(colors.ink)
    };
    let name = pen.texts.get(if form.subject.known.is_some() {
        "bookmark.edit"
    } else {
        "bookmark.add"
    });
    let place = Area::new(left, y, inside, TITLE_LINE);
    pen.text(&name, place, title);
    pen.part(Id::FormTitle, place, Role::Status, name);
    y += TITLE_LINE + GAP;
    let mut folder = Area::default();
    for (line, name) in [
        (Entry::Title, "bookmark.title"),
        (Entry::Address, "bookmark.url"),
        (Entry::Folder, "bookmark.folder"),
    ] {
        folder = Area::new(left, y + LINE + UNDER, inside, CONTROL);
        let place = Area::new(left, y, inside, LINE);
        entry_of(pen, form, line, name, place, folder);
        y += entry + GAP;
    }
    buttons(pen, form, Area::new(left, y, inside, CONTROL));
    let whole = all.around(shadow);
    match &form.folders {
        Some(list) => folders(pen, form, list, folder).map_or(whole, |list| whole.around(list)),
        None => whole,
    }
}

/// A field and its name.
fn entry_of(pen: &mut Pen<'_>, form: &Form, entry: Entry, name: &str, label: Area, area: Area) {
    let colors = pen.colors;
    let name = pen.texts.get(name);
    pen.text(&name, label, pen.ink(colors.ink_soft));
    let is_wrong = form.missing == Some(entry);
    let mut said = name;
    if is_wrong {
        let fault = pen.texts.get("bookmark.missing");
        let size = pen.measure(&fault, SIZE);
        let place = Area::new(label.right() - size, label.y, size, LINE);
        pen.text(&fault, place, pen.ink(colors.danger));
        said = format!("{said}, {fault}");
    }
    let text = form.text(entry);
    let has_list = entry == Entry::Folder && has_folders(pen.state);
    let arrow = if has_list { ARROW } else { 0.0 };
    let letters = ((area.width - 16.0 - arrow) / pen.letter(SIZE)) as usize;
    let shown = if entry == Entry::Address {
        shown_address(text, letters)
    } else {
        text.to_owned()
    };
    let hint = pen.texts.get("bookmark.no-folder");
    let written = Written {
        text: &shown,
        hint: if entry == Entry::Folder { &hint } else { "" },
        is_writing: form.writing == Some(entry),
        has_keyboard: form.current == Id::Entry(entry),
        is_wrong,
        button: arrow,
    };
    text.clone_into(&mut field(pen, Id::Entry(entry), area, said, written).value);
    if has_list {
        let cell = pen.cell();
        let place = Area::new(area.right() - arrow, area.y, arrow, area.height).inside(2.0 * cell);
        let look = Look {
            is_open: form.folders.is_some(),
            ..Look::default()
        };
        let name = pen.texts.get("bookmark.folders");
        icon_button(pen, Id::ShowFolders, place, &icons::CARET_DOWN, name, look);
    }
}

/// An address in this many letters. The end of the name of its site tells whose it is: it is always there.
fn shown_address(address: &str, letters: usize) -> String {
    let count = address.chars().count();
    if count <= letters || letters < 3 {
        return address.to_owned();
    }
    let start = address.find("://").map_or(0, |start| start + 3);
    let end = address[start..].find(['/', '?', '#']);
    let end = end.map_or(address.len(), |end| start + end);
    let site = address[..end].chars().count();
    if site < letters {
        let shown: String = address.chars().take(letters - 1).collect();
        return format!("{shown}…");
    }
    let (room, rest) = if site < count {
        (letters - 2, "…")
    } else {
        (letters - 1, "")
    };
    let shown: String = address.chars().skip(site - room).take(room).collect();
    format!("…{shown}{rest}")
}

/// The one that removes the bookmark is far from the others.
fn buttons(pen: &mut Pen<'_>, form: &Form, area: Area) {
    if form.subject.known.is_some() {
        let name = pen.texts.get("bookmark.remove");
        let size = button_width(pen, &name);
        let place = Area::new(area.x, area.y, size, area.height);
        let is_current = form.current == Id::RemoveBookmark;
        button(pen, Id::RemoveBookmark, place, name, false, is_current);
    }
    let save = pen.texts.get("save");
    let cancel = pen.texts.get("cancel");
    let (save_size, cancel_size) = (button_width(pen, &save), button_width(pen, &cancel));
    let right = area.right() - save_size;
    for (id, name, x, size, is_primary) in [
        (
            Id::LeaveForm,
            cancel,
            right - 8.0 - cancel_size,
            cancel_size,
            false,
        ),
        (Id::SaveBookmark, save, right, save_size, true),
    ] {
        let place = Area::new(x, area.y, size, area.height);
        button(pen, id, place, name, is_primary, form.current == id);
    }
}

/// The folders that exist, over the buttons. Returns their place, with its shadow.
fn folders(pen: &mut Pen<'_>, form: &Form, list: &Folders, field: Area) -> Option<Area> {
    let names = form.offered(pen.state);
    if names.is_empty() {
        return None;
    }
    let colors = pen.colors;
    let cell = pen.cell();
    let edge = 4.0 + cell;
    let top = field.bottom() + 4.0;
    let room = (pen.height - top - 2.0 * edge - EDGE) / ROW;
    let shown = names.len().min(MOST).min(room.max(1.0) as usize);
    let height = shown as f64 * ROW;
    let all = Area::new(field.x, top, field.width, height + 2.0 * edge);
    let shadow = Area::new(
        all.x + 2.0 * cell,
        all.y + 2.0 * cell,
        all.width,
        all.height,
    );
    pen.rounded(shadow, colors.shade);
    pen.rounded_frame(all, colors.line_strong, colors.raised);
    pen.part(Id::FoldersFrame, all, Role::None, String::new());

    let area = Area::new(all.x + edge, all.y + edge, all.width - 2.0 * edge, height);
    let whole = names.len() as f64 * ROW;
    let hidden = whole - height;
    let mut scroll = list.scroll.clamp(0.0, hidden);
    if let Some(current) = list.current.filter(|_| list.is_followed) {
        let place = current as f64 * ROW;
        scroll = scroll.min(place).max(place + ROW - height);
    }
    pen.scrolls.folders = scroll;
    let former = pen.clip;
    pen.clip = Clip::sharp(pen.units.rect(area));
    for (index, name) in names.iter().enumerate() {
        let place = Area::new(
            area.x,
            area.y + index as f64 * ROW - scroll,
            area.width,
            ROW,
        );
        let id = Id::KnownFolder(index);
        let is_current = list.current == Some(index);
        if is_current {
            pen.touched(place, colors.lamp_soft);
            let light = Area::new(place.x, place.y, 2.0 * cell, ROW);
            pen.touched(light, colors.lamp_fill);
        } else if pen.view.hover == Some(id) {
            pen.touched(place, colors.hover);
        }
        let side = pen.icon_side();
        let color = if is_current {
            colors.ink
        } else {
            colors.ink_soft
        };
        pen.icon(
            &icons::FOLDER,
            Area::new(place.x + 8.0, place.y, side, ROW),
            color,
        );
        let left = place.x + side + 16.0;
        let text = Area::new(left, place.y, place.right() - 8.0 - left, ROW);
        pen.shortened(name, text, pen.ink(colors.ink));
        let part = pen.part(id, place, Role::Option, (*name).to_owned());
        part.is_selected = is_current;
    }
    pen.clip = former;
    if hidden > 0.0 {
        let part = |length: f64| length * height / whole;
        let bar = Area::new(
            area.right() + cell,
            area.y + part(scroll),
            cell,
            part(height).max(4.0 * cell),
        );
        pen.fill(bar, colors.line_strong);
    }
    Some(all.around(shadow))
}

#[cfg(test)]
mod tests {
    use super::shown_address;

    /// A page chooses its address: the start of a long name can look like another site.
    #[test]
    fn the_end_of_the_name_of_a_site_is_never_cut() {
        for (address, shown) in [
            ("https://sea.test/", "https://sea.test/"),
            ("https://sea.test/a/long/path", "https://sea.test/a/…"),
            ("https://bank.test.evil.example/", "….test.evil.example…"),
            ("https://bank.test.evil.example", "…k.test.evil.example"),
            ("https://sea.test/?a#://b/", "https://sea.test/?a…"),
        ] {
            assert_eq!(shown_address(address, 20), shown);
        }
    }
}
