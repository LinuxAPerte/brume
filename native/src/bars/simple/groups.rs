//! The name of a group of tabs, and the line of its colour.

use super::icons;
use crate::{
    art::icons::symbols,
    column::Column,
    geometry::Area,
    pen::Pen,
    scene::{Id, Role},
    shades,
    state::{Group, Tab},
};

/// Widest name.
const WIDEST: f64 = 150.0;
/// Between two things of the line.
const GAP: f64 = 8.0;
/// Icons shown for a folded group.
const SHOWN: usize = 4;

/// The name of a group in its colour, on a line of 32 pixels. Returns where it ends.
pub fn label(pen: &mut Pen<'_>, name: &str, colour: usize, x: f64, y: f64) -> f64 {
    let [_, behind, color] = shades::group(&pen.colors, colour);
    let ink = pen.plain(color).sized(12.5).weighing(600);
    let name = pen.fitting(&pen.texts.group(name), WIDEST - 18.0, ink);
    let text = Area::new(x + 9.0, y + 4.0, pen.width(&name, ink), 24.0);
    let label = Area::new(x, text.y, text.width + 18.0, text.height);
    pen.round(label, 7.0, behind);
    pen.text(&name, text, ink);
    label.right()
}

fn part(pen: &mut Pen<'_>, group: &Group, area: Area, count: usize) {
    let count = pen.texts.count("group.count", count as u64);
    let name = format!("{}, {count}", pen.texts.group(&group.name));
    pen.part(
        Id::Column(Column::Group(group.id)),
        area,
        Role::Button,
        name,
    );
}

/// The name in its colour, the number of tabs, and their first icons when the group is folded.
pub fn wide(pen: &mut Pen<'_>, group: &Group, tabs: &[&Tab], area: Area) {
    let end = label(pen, &group.name, group.colour, area.x + 2.0, area.y);
    let soft = pen.plain(pen.colors.ink_soft).sized(12.5);
    let count = tabs.len().to_string();
    let width = pen.width(&count, soft);
    let place = Area::new(end + GAP, area.y, width, area.height);
    pen.text(&count, place, soft);
    let caret = Area::new(area.right() - 18.0, area.y, 14.0, area.height);
    let symbol = if group.is_folded {
        let shown = &tabs[..tabs.len().min(SHOWN)];
        let mut x = caret.x - GAP - 20.0 * shown.len() as f64 + 4.0;
        for tab in shown {
            let place = Area::new(x, area.y, 16.0, area.height);
            icons::tab(pen, tab, place, icons::SMALL, pen.colors.ink_soft);
            x += 20.0;
        }
        &symbols::CARET_RIGHT
    } else {
        &symbols::CARET_DOWN
    };
    pen.symbol(symbol, caret, 14.0, pen.colors.ink_soft);
    part(pen, group, area, tabs.len());
}

/// The icons of a folded group in a narrow column.
pub fn narrow(pen: &mut Pen<'_>, group: &Group, tabs: &[&Tab], area: Area) {
    let tile = area.middle(43.0, 43.0);
    pen.round(tile, 10.0, shades::group_tile(group.colour));
    for (place, tab) in tabs.iter().take(SHOWN).enumerate() {
        let (column, row) = ((place % 2) as f64, (place / 2) as f64);
        let (x, y) = (tile.x + 5.0 + 18.0 * column, tile.y + 5.0 + 18.0 * row);
        let place = Area::new(x, y, 15.0, 15.0);
        icons::tab(pen, tab, place, icons::TILE, pen.colors.ink_soft);
    }
    part(pen, group, area, tabs.len());
}

/// The line along the tabs of an open group.
pub fn line(pen: &mut Pen<'_>, group: &Group, x: f64, tabs: Area) {
    let line = Area::new(x, tabs.y + 3.0, 2.5, tabs.height - 6.0);
    let [color, ..] = shades::group(&pen.colors, group.colour);
    pen.round(line, 2.0, color);
}

/// In a narrow column, this line is all that says the name of an open group, and folds it.
pub fn narrow_line(pen: &mut Pen<'_>, group: &Group, count: usize, tabs: Area) {
    line(pen, group, tabs.x - 7.0, tabs);
    let area = Area::new(tabs.x - 11.0, tabs.y, 11.0, tabs.height);
    part(pen, group, area, count);
}
