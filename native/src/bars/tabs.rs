//! The tabs, on the side or at the top.

use super::{BAR, Look, STRIP, address::title_of, companion, controls, icon_button, toolbar};
use crate::{
    art::{Icon, icons},
    canvas::Clip,
    geometry::Area,
    pen::{Ink, Pen, width},
    scene::{Id, Role},
    state::{Bookmark, Kind, Tab},
    texts::Texts,
    theme::Color,
};

const GAP: f64 = 2.0;
const HEIGHT: f64 = 36.0;
const WIDEST: f64 = 208.0;
const NARROWEST: f64 = 96.0;
/// The tab in use keeps the place of its button.
const NARROWEST_IN_USE: f64 = 144.0;
/// Room of a small button.
const ICON: f64 = 24.0;
/// Room between two things of a tab.
const SPACE: f64 = 6.0;

/// Tabs and buttons of the window, when the tabs are at the top.
pub fn strip(pen: &mut Pen<'_>, width: f64) {
    let bar = Area::new(0.0, 0.0, width, STRIP);
    pen.fill(bar, pen.colors.mist);
    pen.part(Id::Drag, bar, Role::None, String::new());
    let state = pen.state;
    let count = state.tabs.list.len();
    let gaps = GAP * count.saturating_sub(1) as f64;
    let left = 8.0;
    // The button for a new tab, a place to take the window, and its buttons.
    let buttons = controls(pen);
    let room = (width - left - 40.0 - 32.0 - buttons).max(0.0);
    let (other, in_use) = widths(count, room - gaps);
    let whole = other * count.saturating_sub(1) as f64 + in_use + gaps;
    let shown = whole.min(room);
    let start = |index: usize| index as f64 * (other + GAP);
    let active = active(pen).map(|index| (start(index), start(index) + in_use));
    let scroll = scroll(pen, whole, shown, active);
    let former = pen.clip;
    let fade = pen.units.pixels(32.0);
    pen.clip = Clip {
        area: pen.units.rect(Area::new(left, 0.0, shown, STRIP)),
        fade_left: if scroll > 0.5 { fade } else { 0 },
        fade_right: if whole - shown - scroll > 0.5 {
            fade
        } else {
            0
        },
    };
    let mut x = left - scroll;
    for tab in &state.tabs.list {
        let is_active = state.tabs.active == Some(tab.id);
        let width = if is_active { in_use } else { other };
        draw_tab(pen, tab, Area::new(x, 4.0, width, HEIGHT), is_active, false);
        x += width + GAP;
    }
    pen.clip = former;
    let button = Area::new(left + shown + 4.0, 4.0, HEIGHT, HEIGHT);
    new_tab(pen, button, false);
    toolbar::window_controls(pen, Area::new(width - buttons, 0.0, buttons, STRIP));
}

/// The place of the active tab among the others.
pub fn active(pen: &Pen<'_>) -> Option<usize> {
    let tabs = &pen.state.tabs;
    tabs.list.iter().position(|tab| Some(tab.id) == tabs.active)
}

/// How far the tabs are scrolled. The active one comes in sight when it changes: `active` is its start and its end in the
/// whole list.
pub fn scroll(pen: &mut Pen<'_>, whole: f64, shown: f64, active: Option<(f64, f64)>) -> f64 {
    let mut scroll = pen.view.tabs_scroll;
    if let (true, Some((start, end))) = (pen.view.follows_tab, active) {
        scroll = scroll.max(end - shown).min(start);
    }
    pen.scrolls.tabs = scroll.clamp(0.0, whole - shown);
    pen.scrolls.tabs
}

/// Width of the tabs that are not in use, and of the one that is.
pub fn widths(count: usize, room: f64) -> (f64, f64) {
    let each = room / count.max(1) as f64;
    if each >= WIDEST {
        return (WIDEST, WIDEST);
    }
    if each >= NARROWEST_IN_USE {
        return (each, each);
    }
    let others = count.saturating_sub(1).max(1) as f64;
    let other = (room - NARROWEST_IN_USE) / others;
    (other.max(NARROWEST), NARROWEST_IN_USE)
}

/// The tabs on the side. Returns the width of the whole bar.
pub fn sidebar(pen: &mut Pen<'_>, height: f64) -> f64 {
    let state = pen.state;
    let is_collapsed = state.settings.sidebar_collapsed;
    let width = match (is_collapsed, pen.is_narrow) {
        (true, _) => 60.0,
        (false, true) => 200.0,
        (false, false) => 240.0,
    };
    let bar = Area::new(0.0, 0.0, width, height);
    pen.fill(bar, pen.colors.mist);
    pen.part(Id::Drag, bar, Role::None, String::new());
    let key = if is_collapsed {
        "sidebar.expand"
    } else {
        "sidebar.collapse"
    };
    let name = pen.texts.get(key);
    icon_button(
        pen,
        Id::Collapse,
        Area::new(10.0, 8.0, 36.0, 32.0),
        &icons::SIDEBAR_SIMPLE,
        name,
        Look::default(),
    );
    let count = state.tabs.list.len() as f64;
    let whole = 2.0 + count * (HEIGHT + GAP) - GAP + 2.0;
    // The stroke leaves its place to the tabs in a small window.
    let has_companion = !is_collapsed && height > 480.0;
    let under = if has_companion {
        companion::HEIGHT + 8.0
    } else {
        0.0
    };
    let room = (height - BAR - HEIGHT - GAP - under).max(0.0);
    let shown = whole.min(room);
    let start = |index: usize| 2.0 + index as f64 * (HEIGHT + GAP);
    let active = active(pen).map(|index| (start(index), start(index) + HEIGHT));
    let scroll = scroll(pen, whole, shown, active);
    let former = pen.clip;
    pen.clip = Clip::sharp(pen.units.rect(Area::new(0.0, BAR, width, shown)));
    let inside = if is_collapsed { 44.0 } else { width - 16.0 };
    let mut y = BAR + 2.0 - scroll;
    for tab in &state.tabs.list {
        let is_active = state.tabs.active == Some(tab.id);
        let area = Area::new(8.0, y, inside, HEIGHT);
        if is_collapsed {
            draw_collapsed(pen, tab, area, is_active);
        } else {
            draw_tab(pen, tab, area, is_active, true);
        }
        y += HEIGHT + GAP;
    }
    if whole > shown {
        let thumb = (shown * shown / whole).max(16.0);
        let top = BAR + scroll * (shown - thumb) / (whole - shown);
        pen.fill(
            Area::new(width - 4.0, top, 4.0, thumb),
            pen.colors.line_strong,
        );
    }
    pen.clip = former;
    new_tab(
        pen,
        Area::new(8.0, BAR + shown + 2.0, inside, HEIGHT),
        !is_collapsed,
    );
    if has_companion {
        let place = Area::new(0.0, height - companion::HEIGHT, width, companion::HEIGHT);
        companion::draw(pen, place);
    }
    width
}

fn new_tab(pen: &mut Pen<'_>, area: Area, is_named: bool) {
    let behind = pen.behind(Id::NewTab, false);
    if let Some(color) = behind {
        pen.notched(area, color);
    }
    let color = if behind.is_some() {
        pen.colors.ink
    } else {
        pen.colors.ink_soft
    };
    let name = pen.texts.get("tab.new");
    if is_named {
        let side = pen.icon_side();
        pen.icon(
            &icons::PLUS,
            Area::new(area.x + 10.0, area.y, side, area.height),
            color,
        );
        let start = area.x + 10.0 + side + SPACE;
        let place = Area::new(start, area.y, area.right() - 10.0 - start, area.height);
        pen.text(&name, place, pen.ink(color));
    } else {
        pen.icon(&icons::PLUS, area, color);
    }
    pen.part(Id::NewTab, area, Role::Button, name);
    if pen.view.focus == Some(Id::NewTab) {
        pen.outline(area.inside(-pen.cell()), pen.colors.lamp);
    }
}

/// The box of a tab. Returns the colour of what it holds.
fn background(pen: &mut Pen<'_>, id: u32, area: Area, is_active: bool, is_side: bool) -> Color {
    let is_hovered = matches!(
        pen.view.hover,
        Some(Id::Tab(over) | Id::CloseTab(over) | Id::MuteTab(over)) if over == id
    );
    if is_active {
        pen.framed(area, pen.colors.line_strong, pen.colors.raised);
        pen.lit(area, pen.colors.lamp_fill, is_side);
    } else if is_hovered {
        pen.notched(area, pen.colors.hover);
    }
    if pen.view.focus == Some(Id::Tab(id)) {
        pen.outline(area, pen.colors.lamp);
    }
    if is_active || is_hovered {
        pen.colors.ink
    } else {
        pen.colors.ink_soft
    }
}

/// What a screen reader says of a tab: its title, then what the others see on its icon.
pub fn said(tab: &Tab, title: &str, is_active: bool, texts: Texts) -> String {
    let states = [
        (tab.waiting && !tab.veiled, "tab.waiting"),
        (tab.asking && !is_active, "tab.asking"),
        (tab.gave_memory, "tab.gave-memory"),
    ];
    let states = states.into_iter().filter(|(is_true, _)| *is_true);
    let states = states.map(|(_, key)| texts.get(key));
    let all: Vec<_> = std::iter::once(title.to_owned()).chain(states).collect();
    all.join(", ")
}

fn draw_tab(pen: &mut Pen<'_>, tab: &Tab, area: Area, is_active: bool, is_side: bool) {
    let color = background(pen, tab.id, area, is_active, is_side);
    let title = title_of(tab, pen.texts);
    let name = said(tab, &title, is_active, pen.texts);
    let part = pen.part(Id::Tab(tab.id), area, Role::Tab, name);
    part.is_selected = is_active;
    let cell = pen.cell();
    // The light at the top does not touch the icon.
    let inner = if is_side {
        area
    } else {
        Area::new(
            area.x,
            area.y + 2.0 * cell,
            area.width,
            area.height - 2.0 * cell,
        )
    };
    let place = |x: f64, width: f64| Area::new(x, inner.y, width, inner.height);
    let start = area.x + cell + 8.0;
    let icon = tab_icon_width(pen, tab);
    tab_icon(pen, tab, place(start, icon), color);
    let mut end = area.right() - cell - 4.0;
    let is_used = is_active
        || pen.view.focus == Some(Id::Tab(tab.id))
        || matches!(
            pen.view.hover,
            Some(Id::Tab(id) | Id::CloseTab(id) | Id::MuteTab(id)) if id == tab.id
        );
    let button = |x: f64| place(x, ICON).middle(ICON, ICON);
    if is_used {
        end -= ICON;
        let name = pen.texts.get("tab.close");
        let id = Id::CloseTab(tab.id);
        icon_button(pen, id, button(end), &icons::SMALL_X, name, Look::default());
        end -= SPACE;
    }
    if tab.playing || tab.muted {
        end -= ICON;
        let (key, icon) = sound(tab);
        let name = pen.texts.get(key);
        icon_button(
            pen,
            Id::MuteTab(tab.id),
            button(end),
            icon,
            name,
            Look::default(),
        );
        end -= SPACE;
    }
    if tab.asking && !is_active {
        end -= ICON;
        asking(pen, place(end, ICON).middle(8.0, 8.0));
        end -= SPACE;
    }
    let left = start + icon + SPACE;
    pen.text(&title, place(left, end - left), pen.ink(color));
}

/// Only the icon, with what matters on its corners.
fn draw_collapsed(pen: &mut Pen<'_>, tab: &Tab, area: Area, is_active: bool) {
    let color = background(pen, tab.id, area, is_active, true);
    let title = title_of(tab, pen.texts);
    let name = said(tab, &title, is_active, pen.texts);
    let part = pen.part(Id::Tab(tab.id), area, Role::Tab, name);
    part.is_selected = is_active;
    let cell = pen.cell();
    let shift = if is_active { 2.0 } else { 0.0 };
    tab_icon(
        pen,
        tab,
        Area::new(area.x + shift, area.y, area.width, area.height),
        color,
    );
    if tab.asking && !is_active {
        asking(
            pen,
            Area::new(area.right() - cell - 12.0, area.y + cell + 2.0, 8.0, 8.0),
        );
    }
    if tab.playing || tab.muted {
        let (key, icon) = sound(tab);
        let place = Area::new(
            area.right() - cell - 18.0,
            area.bottom() - cell - 18.0,
            16.0,
            16.0,
        );
        // One empty cell between the two drawings.
        let around = Area::new(place.x - cell, place.y - cell, 16.0 + cell, 16.0 + cell);
        let behind = if is_active {
            pen.colors.raised
        } else {
            pen.colors.mist
        };
        pen.fill(around, behind);
        pen.icon(icon, place, color);
        let name = pen.texts.get(key);
        pen.part(Id::MuteTab(tab.id), place, Role::Button, name);
    }
}

/// What the button of the sound does, and its icon.
pub fn sound(tab: &Tab) -> (&'static str, &'static Icon) {
    if tab.muted {
        ("tab.unmute", &icons::SMALL_SPEAKER_SLASH)
    } else {
        ("tab.mute", &icons::SMALL_SPEAKER_HIGH)
    }
}

/// This tab waits for an answer.
fn asking(pen: &mut Pen<'_>, area: Area) {
    let edge = area.inside(-pen.cell());
    pen.fill(edge, pen.colors.line_strong);
    pen.fill(area, pen.colors.lamp_fill);
}

/// The icons that are not drawn by Brume have the size of the style, not the one of the cells.
pub fn tab_icon_width(pen: &Pen<'_>, tab: &Tab) -> f64 {
    let is_page = !tab.veiled && tab.kind == Kind::Page;
    if is_page && tab.loading {
        8.0 + 8.0 * pen.cell()
    } else if is_page && !tab.problem && !tab.bubble {
        24.0
    } else {
        pen.icon_side()
    }
}

pub fn tab_icon(pen: &mut Pen<'_>, tab: &Tab, area: Area, color: Color) {
    let strength = pen.strength;
    if tab.waiting && !tab.veiled {
        pen.strength *= 0.45;
    }
    let icon = if tab.veiled {
        Some(&icons::EYE_SLASH)
    } else if tab.kind == Kind::Settings {
        Some(&icons::GEAR)
    } else if tab.kind == Kind::NewTab {
        Some(&icons::MIST)
    } else if tab.loading {
        wait(pen, area, color);
        None
    } else if tab.problem {
        Some(&icons::WARNING)
    } else if tab.bubble {
        Some(&icons::BUBBLE)
    } else if site_icon(pen, tab, area) {
        None
    } else if !letter(pen, &super::address::host_of(&tab.url), area) {
        Some(&icons::GLOBE)
    } else {
        None
    };
    if let Some(icon) = icon {
        pen.icon(icon, area, color);
    }
    pen.strength = strength;
}

/// The icon that the site gave. Returns whether there is one.
fn site_icon(pen: &mut Pen<'_>, tab: &Tab, area: Area) -> bool {
    let size = pen.units.pixels(16.0);
    let icon = tab
        .icon
        .and_then(|version| pen.gallery.icon(tab.id, version, size));
    if let Some(icon) = &icon {
        let place = area.middle(16.0, 16.0);
        pen.picture(icon, place.x, place.y, 1);
    }
    icon.is_some()
}

/// The icon that Brume kept, or the first letter of the name of the bookmark.
pub fn bookmark_icon(pen: &mut Pen<'_>, bookmark: &Bookmark, area: Area) {
    let place = area.middle(16.0, 16.0);
    // The others are only read once they are in sight.
    let is_seen = !pen.units.rect(place).common(pen.clip.area).is_empty();
    let name = bookmark.icon.as_deref().filter(|_| is_seen);
    let size = pen.units.pixels(16.0);
    if let Some(icon) = name.and_then(|name| pen.gallery.kept_icon(name, size)) {
        pen.picture(&icon, place.x, place.y, 1);
    } else if !letter(pen, &bookmark.title, area) {
        pen.icon(&icons::GLOBE, area, pen.colors.ink_soft);
    }
}

/// The first letter of the name of a site. Returns whether there is one.
pub fn letter(pen: &mut Pen<'_>, name: &str, area: Area) -> bool {
    let name = name.strip_prefix("www.").unwrap_or(name).trim();
    let Some(letter) = name.chars().next() else {
        return false;
    };
    let letter: String = letter.to_uppercase().collect();
    let square = area.middle(16.0, 16.0);
    pen.fill(square, pen.colors.press);
    let ink = Ink {
        weight: 700,
        size: 11.0,
        line: 16.0,
        ..pen.ink(pen.colors.ink)
    };
    let size = width(&letter, ink.size);
    pen.text(&letter, square.middle(size, 16.0), ink);
    true
}

/// Three dots that jump one after the other: a page is on its way.
fn wait(pen: &mut Pen<'_>, area: Area, color: Color) {
    let cell = pen.cell();
    let square = area.middle(8.0 * cell, 8.0 * cell);
    let beat = pen.beat();
    for dot in 0..3 {
        let height = if beat == dot { 2.0 } else { 5.0 };
        let x = square.x + 3.0 * f64::from(dot) * cell;
        let y = square.y + height * cell;
        pen.fill(Area::new(x, y, 2.0 * cell, 2.0 * cell), color);
    }
}
