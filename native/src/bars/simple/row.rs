//! A tab in the column, and the button for a new one.

use super::{Look, RADIUS, button, icons};
use crate::{
    art::icons::symbols,
    bars::{
        address::title_of,
        tabs::{said, sound},
    },
    geometry::Area,
    pen::Pen,
    scene::{Id, Role},
    state::Tab,
    theme::Color,
};

/// Between two things of a line, and before the first one.
const GAP: f64 = 10.0;
/// Of a small button.
const BUTTON: f64 = 24.0;
const RADIUS_NARROW: f64 = 10.0;

fn is_over(pen: &Pen<'_>, tab: u32) -> bool {
    matches!(
        pen.view.hover,
        Some(Id::Tab(id) | Id::CloseTab(id) | Id::MuteTab(id)) if id == tab
    )
}

/// The box of a tab, and what a screen reader says of it. Returns the colour of its text.
pub fn background(pen: &mut Pen<'_>, tab: &Tab, area: Area, radius: f64) -> Color {
    let is_active = pen.state.tabs.active == Some(tab.id);
    if is_active {
        pen.lifted(area, radius);
    } else if is_over(pen, tab.id) {
        pen.round(area, radius, pen.colors.hover);
    }
    let title = title_of(tab, pen.texts);
    let name = said(tab, &title, is_active, pen.texts);
    pen.part(Id::Tab(tab.id), area, Role::Tab, name).is_selected = is_active;
    if tab.is_asleep() {
        pen.colors.ink_soft
    } else {
        pen.colors.ink
    }
}

pub fn wide(pen: &mut Pen<'_>, tab: &Tab, area: Area) {
    let color = background(pen, tab, area, RADIUS);
    let is_active = pen.state.tabs.active == Some(tab.id);
    if is_active {
        let light = Area::new(area.x, area.y + 10.0, 3.0, area.height - 20.0);
        pen.round(light, 2.0, pen.colors.lamp);
    }
    content(pen, tab, area, color);
}

/// The icon, the title and the buttons. The tabs at the top have the same ones.
pub fn content(pen: &mut Pen<'_>, tab: &Tab, area: Area, color: Color) {
    let is_active = pen.state.tabs.active == Some(tab.id);
    let place = |x: f64, width: f64| Area::new(x, area.y, width, area.height);
    let icon = place(area.x + GAP, 20.0);
    icons::tab(pen, tab, icon, icons::ROW, color);
    let mut end = area.right() - 6.0;
    let mut next = || {
        end -= BUTTON;
        let button = place(end, BUTTON).middle(BUTTON, BUTTON);
        end -= GAP;
        button
    };
    let small = Look {
        side: 16.0,
        radius: 6.0,
        ..Look::new(pen.colors.ink)
    };
    if is_active || is_over(pen, tab.id) {
        let name = pen.texts.get("tab.close");
        button(pen, Id::CloseTab(tab.id), next(), &symbols::X, name, small);
    }
    if tab.playing || tab.muted {
        let (key, icon) = sound(tab);
        let look = Look {
            color: pen.colors.ink_soft,
            ..small
        };
        let name = pen.texts.get(key);
        button(pen, Id::MuteTab(tab.id), next(), icon.symbol, name, look);
    }
    if tab.asking && !is_active {
        pen.round(next().middle(8.0, 8.0), 4.0, pen.colors.lamp_fill);
    }
    let start = icon.right() + GAP;
    let ink = pen.plain(color);
    let ink = if is_active { ink.weighing(550) } else { ink };
    let title = title_of(tab, pen.texts);
    pen.text(&title, place(start, end - start), ink);
}

/// Only the icon, with what matters on its corners.
pub fn narrow(pen: &mut Pen<'_>, tab: &Tab, area: Area) {
    let color = background(pen, tab, area, RADIUS_NARROW);
    let is_active = pen.state.tabs.active == Some(tab.id);
    let shift = if is_active { 0.0 } else { 2.0 };
    let icon = Area::new(area.x + shift, area.y, area.width, area.height);
    icons::tab(pen, tab, icon, icons::ROW, color);
    if is_active {
        let light = Area::new(area.x, area.y + 10.0, 3.0, area.height - 20.0);
        pen.round(light, 2.0, pen.colors.lamp);
    }
    if tab.asking && !is_active {
        let dot = Area::new(area.right() - 12.0, area.y + 2.0, 8.0, 8.0);
        pen.round(dot, 4.0, pen.colors.lamp_fill);
    }
    if tab.playing || tab.muted {
        let (key, icon) = sound(tab);
        let place = Area::new(area.right() - 18.0, area.bottom() - 18.0, 16.0, 16.0);
        pen.round(place.inside(-1.0), 6.0, pen.colors.mist);
        pen.symbol(icon.symbol, place, 14.0, pen.colors.ink_soft);
        let name = pen.texts.get(key);
        pen.part(Id::MuteTab(tab.id), place, Role::Button, name);
    }
}

pub fn new_tab(pen: &mut Pen<'_>, area: Area, is_named: bool) {
    let behind = pen.behind(Id::NewTab, false);
    let radius = if is_named { RADIUS } else { RADIUS_NARROW };
    if let Some(color) = behind {
        pen.round(area, radius, color);
    }
    let color = behind.map_or(pen.colors.ink_soft, |_| pen.colors.ink);
    let name = pen.texts.get("tab.new");
    if is_named {
        let icon = Area::new(area.x + GAP, area.y, 20.0, area.height);
        pen.symbol(&symbols::PLUS, icon, 20.0, color);
        let start = icon.right() + GAP;
        let end = keys(pen, "Ctrl T", area) - GAP;
        let place = Area::new(start, area.y, end - start, area.height);
        pen.text(&name, place, pen.plain(color));
    } else {
        pen.symbol(&symbols::PLUS, area, 20.0, color);
    }
    pen.part(Id::NewTab, area, Role::Button, name);
}

/// The keys that do the same as a button, at its end. Returns where they start.
pub fn keys(pen: &mut Pen<'_>, keys: &str, button: Area) -> f64 {
    let ink = pen.plain(pen.colors.ink_soft).sized(11.5);
    let width = pen.width(keys, ink);
    let start = button.right() - GAP - width;
    pen.text(keys, Area::new(start, button.y, width, button.height), ink);
    start
}
