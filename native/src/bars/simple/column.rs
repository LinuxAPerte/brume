//! The column: what finds a tab, the pinned sites, the groups of tabs, the other tabs, and the foot.

use super::{Look, RADIUS, SMALL, button, groups, offer, pins, row};
use crate::{
    art::icons::symbols,
    bars::tabs::scroll,
    canvas::Clip,
    column::Column,
    geometry::Area,
    pen::Pen,
    scene::{Id, Role},
    state::{Group, Settings, Tab},
};

const WIDE: f64 = 292.0;
/// The same in a window that has less room.
const LESS: f64 = 236.0;
const NARROW: f64 = 68.0;
/// Widest window that has less room.
const CLOSE: f64 = 1000.0;
/// Around what the column holds.
const LEFT: f64 = 12.0;
const RIGHT: f64 = 10.0;
const TOP: f64 = 2.0;
/// Height of a tab in a narrow column.
pub const TAB: f64 = 40.0;
/// Of the name of a group, and of its icons in a narrow column.
const HEAD: f64 = 32.0;
const TILE: f64 = 44.0;

pub fn is_narrow(settings: &Settings, width: f64) -> bool {
    settings.sidebar_collapsed || width <= SMALL
}

pub fn width(pen: &Pen<'_>) -> f64 {
    if is_narrow(&pen.state.settings, pen.width) {
        NARROW
    } else if pen.width <= CLOSE {
        LESS
    } else {
        WIDE
    }
}

pub fn draw(pen: &mut Pen<'_>, column: Area) {
    pen.part(Id::Drag, column, Role::None, String::new());
    let is_narrow = is_narrow(&pen.state.settings, pen.width);
    let inside = Area::new(
        column.x + LEFT,
        column.y + TOP,
        column.width - LEFT - RIGHT,
        column.height - TOP - RIGHT,
    );
    let mut y = finder(pen, inside, is_narrow);
    y = pins::draw(pen, inside, y, is_narrow);
    let foot = Area::new(inside.x, inside.bottom() - 36.0, inside.width, 36.0);
    footer(pen, foot, is_narrow);
    let mut end = foot.y - 8.0;
    if !is_narrow {
        end = offer::draw(pen, Area::new(inside.x, 0.0, inside.width, end));
    }
    let room = Area::new(inside.x, y, inside.width, (end - y).max(0.0));
    tabs(pen, room, column.width, is_narrow);
}

/// A thin line under a part of a narrow column. Returns where the next part starts.
pub fn under(pen: &mut Pen<'_>, inside: Area, y: f64) -> f64 {
    let line = pen.line();
    pen.fill(
        Area::new(inside.x, y + 9.0, inside.width, line),
        pen.colors.line,
    );
    y + 18.0 + line
}

/// Returns where the next part starts.
fn finder(pen: &mut Pen<'_>, inside: Area, is_narrow: bool) -> f64 {
    let has_overview = pen.state.settings.has_button("overview") && !is_narrow;
    let (width, height, radius) = if is_narrow {
        (inside.width, 40.0, 10.0)
    } else if has_overview {
        (inside.width - 40.0, 34.0, RADIUS)
    } else {
        (inside.width, 34.0, RADIUS)
    };
    let area = Area::new(inside.x, inside.y, width, height);
    let is_over = pen.view.hover == Some(Id::Column(Column::Find));
    let color = if is_over {
        pen.colors.press
    } else {
        pen.colors.field
    };
    pen.round(area, radius, color);
    let name = pen.texts.get("overview.find");
    let soft = pen.colors.ink_soft;
    if is_narrow {
        pen.symbol(&symbols::MAGNIFYING_GLASS, area, 20.0, soft);
        pen.part(Id::Column(Column::Find), area, Role::Button, name);
        return under(pen, inside, area.bottom());
    }
    let icon = Area::new(area.x + 10.0, area.y, 16.0, area.height);
    pen.symbol(&symbols::MAGNIFYING_GLASS, icon, 16.0, soft);
    let start = icon.right() + 9.0;
    let end = row::keys(pen, "Ctrl K", area) - 9.0;
    let ink = pen.plain(soft).sized(13.0);
    pen.text(&name, Area::new(start, area.y, end - start, height), ink);
    pen.part(Id::Column(Column::Find), area, Role::Button, name);
    if has_overview {
        let area = Area::new(area.right() + 6.0, area.y, 34.0, height);
        let is_over = pen.view.hover == Some(Id::Column(Column::Overview));
        if !is_over {
            pen.round(area, RADIUS, pen.colors.field);
        }
        let name = pen.texts.get("overview.title");
        let look = Look::new(pen.colors.ink);
        button(
            pen,
            Id::Column(Column::Overview),
            area,
            &symbols::GRID,
            name,
            look,
        );
    }
    area.bottom() + 10.0
}

/// A part of the list that scrolls.
enum Line<'a> {
    Head(&'a Group, Vec<&'a Tab>),
    /// The tabs of an open group: the line of its colour is along them.
    Along(&'a Group, usize),
    Tab(&'a Tab, bool),
    New,
}

/// The parts of the list with their place and their height, and the height of all of it.
fn lines<'a>(pen: &Pen<'a>, is_narrow: bool) -> (Vec<(f64, f64, Line<'a>)>, f64) {
    let state = pen.state;
    let tab = state.settings.tab_height + if is_narrow { 4.0 } else { 0.0 };
    let mut lines = Vec::new();
    let mut y = 0.0;
    for group in &state.tabs.groups {
        let tabs: Vec<&Tab> = state.tabs.in_group(Some(group.id)).collect();
        let count = tabs.len();
        let whole = tab * count as f64;
        if group.is_folded || !is_narrow {
            let head = if is_narrow { TILE } else { HEAD };
            lines.push((y, head, Line::Head(group, tabs.clone())));
            y += head;
        }
        if !group.is_folded {
            lines.push((y, whole, Line::Along(group, count)));
            for one in tabs {
                lines.push((y, tab, Line::Tab(one, true)));
                y += tab;
            }
        }
        y += if is_narrow { 6.0 } else { 10.0 };
    }
    for one in state.tabs.in_group(None) {
        lines.push((y, tab, Line::Tab(one, false)));
        y += tab;
    }
    lines.push((y, tab, Line::New));
    (lines, y + tab + 4.0)
}

fn tabs(pen: &mut Pen<'_>, room: Area, column: f64, is_narrow: bool) {
    let (lines, whole) = lines(pen, is_narrow);
    let shown = whole.min(room.height);
    let active = pen.state.tabs.active;
    let place = lines.iter().find_map(|(y, height, line)| match line {
        Line::Tab(tab, _) if Some(tab.id) == active => Some((*y, y + height)),
        _ => None,
    });
    let scroll = scroll(pen, whole, shown, place);
    let former = pen.clip;
    let seen = Area::new(0.0, room.y, column, shown);
    pen.clip = Clip::sharp(pen.units.rect(seen).common(former.area));
    let width = if is_narrow { TILE } else { room.width };
    for (y, height, line) in lines {
        let area = Area::new(room.x, room.y + y - scroll, width, height);
        match line {
            Line::Head(group, tabs) if is_narrow => groups::narrow(pen, group, &tabs, area),
            Line::Head(group, tabs) => groups::wide(pen, group, &tabs, area),
            Line::Along(group, count) if is_narrow => {
                groups::narrow_line(pen, group, count, area);
            }
            Line::Along(group, _) => groups::line(pen, group, area.x + 3.0, area),
            Line::Tab(tab, _) if is_narrow => row::narrow(pen, tab, area),
            Line::Tab(tab, is_inside) => {
                let shift = if is_inside { 12.0 } else { 0.0 };
                let area = Area::new(area.x + shift, area.y, area.width - shift, area.height);
                row::wide(pen, tab, area);
            }
            Line::New => row::new_tab(pen, area, !is_narrow),
        }
    }
    if whole > shown && !is_narrow {
        let thumb = (shown * shown / whole).max(16.0);
        let top = room.y + scroll * (shown - thumb) / (whole - shown);
        let bar = Area::new(column - 6.0, top, 4.0, thumb);
        pen.round(bar, 2.0, pen.colors.line_strong);
    }
    pen.clip = former;
}

/// How many tabs sleep, and what opens the settings.
fn footer(pen: &mut Pen<'_>, foot: Area, is_narrow: bool) {
    let soft = pen.colors.ink_soft;
    let look = Look::new(soft);
    let settings = pen.texts.get("settings.title");
    let square = |x: f64| Area::new(x, foot.y + 1.0, 34.0, 34.0);
    if is_narrow {
        let area = foot.middle(34.0, 34.0);
        return button(
            pen,
            Id::Column(Column::Settings),
            area,
            &symbols::GEAR,
            settings,
            look,
        );
    }
    let end = foot.right() + 4.0;
    button(
        pen,
        Id::Column(Column::Settings),
        square(end - 34.0),
        &symbols::GEAR,
        settings,
        look,
    );
    let name = pen.texts.get("action.reopen-tab");
    let reopen = Look {
        is_disabled: !pen.state.tabs.can_reopen,
        ..look
    };
    let area = square(end - 70.0);
    button(
        pen,
        Id::Column(Column::Reopen),
        area,
        &symbols::ARROW_COUNTER_CLOCKWISE,
        name,
        reopen,
    );
    let tabs = pen.state.tabs.list.iter();
    let count = tabs.filter(|tab| tab.is_asleep()).count();
    if count > 0 {
        let icon = Area::new(foot.x + 4.0, foot.y, 16.0, foot.height);
        pen.symbol(&symbols::MOON, icon, 16.0, soft);
        let start = icon.right() + 7.0;
        let place = Area::new(start, foot.y, area.x - 2.0 - start, foot.height);
        let text = pen.texts.count("tab.asleep", count as u64);
        pen.text(&text, place, pen.plain(soft).sized(12.5));
    }
}
