//! The bar over the window: the ways of the page, its address, the tools and the buttons of the window.

use super::{Look, SMALL, address, button};
use crate::{
    art::icons::symbols,
    bars::toolbar::{files, is_open, mode, progress, veil, ways, window_ways},
    column::Column,
    geometry::Area,
    pen::Pen,
    scene::{Id, Role},
    state::Kind,
    theme::{CLOSE, WHITE},
};

const START: f64 = 13.0;
const BUTTON: f64 = 34.0;
const GAP: f64 = 2.0;
/// Of the buttons of the window.
const CONTROLS: f64 = 40.0;
/// Widest address.
const WIDEST: f64 = 640.0;

/// `side` is the width of the column, when there is one under the bar.
pub fn draw(pen: &mut Pen<'_>, bar: Area, side: Option<f64>) {
    pen.part(Id::Drag, bar, Role::None, String::new());
    let strength = pen.strength;
    if !pen.state.window.focused {
        pen.strength = 0.6;
    }
    let is_small = pen.width <= SMALL;
    let space = if is_small { 6.0 } else { 12.0 };
    let y = bar.y + (bar.height - BUTTON) / 2.0;
    let mut x = START;
    if let (Some(side), false) = (side, is_small) {
        pen.strength = strength;
        column_button(pen, Area::new(x, y, BUTTON, BUTTON));
        pen.strength = if pen.state.window.focused { 1.0 } else { 0.6 };
        // The buttons of the page start where it does.
        x = side.max(START + BUTTON + 8.0);
        if pen.state.settings.sidebar_collapsed {
            x = START + BUTTON + 8.0;
        }
    }
    x = navigation(pen, x, y, is_small);
    if side.is_some() {
        x += space;
    }
    let mut end = bar.right();
    if side.is_some() {
        let one = if is_small { 40.0 } else { 46.0 };
        window_controls(pen, Area::new(end - 3.0 * one, bar.y, 3.0 * one, CONTROLS));
        end -= 3.0 * one + if is_small { 4.0 } else { 10.0 };
    } else {
        end -= 8.0;
    }
    end = tools(pen, end, y, is_small) - space;
    pen.strength = strength;
    // The new tab page has its own field, larger.
    let page = pen.state.page.as_ref();
    if page.is_some_and(|page| page.kind == Kind::NewTab) {
        return;
    }
    let room = Area::new(x, bar.y, (end - x).max(0.0), bar.height);
    let place = room.middle(room.width.min(WIDEST), address::HEIGHT);
    address::draw(pen, place);
}

fn column_button(pen: &mut Pen<'_>, area: Area) {
    let is_collapsed = pen.state.settings.sidebar_collapsed;
    let name = pen.texts.get(if is_collapsed {
        "sidebar.expand"
    } else {
        "sidebar.collapse"
    });
    let look = Look::new(pen.colors.ink);
    button(
        pen,
        Id::Collapse,
        area,
        &symbols::SIDEBAR_SIMPLE,
        name,
        look,
    );
}

/// Returns where it ends.
fn navigation(pen: &mut Pen<'_>, mut x: f64, y: f64, is_small: bool) -> f64 {
    for (id, icon, key, is_enabled) in ways(pen) {
        if is_small && id == Id::Forward {
            continue;
        }
        let name = pen.texts.get(key);
        let look = Look {
            is_disabled: !is_enabled,
            ..Look::new(pen.colors.ink)
        };
        let area = Area::new(x, y, BUTTON, BUTTON);
        button(pen, id, area, icon.symbol, name, look);
        x += BUTTON + GAP;
    }
    x - GAP
}

/// The buttons on the right, from the last one to the first. Returns where they start.
fn tools(pen: &mut Pen<'_>, end: f64, y: f64, is_small: bool) -> f64 {
    let settings = &pen.state.settings;
    let mut x = end;
    let mut next = |width: f64| {
        x -= width;
        let area = Area::new(x, y, width, BUTTON);
        x -= GAP;
        area
    };
    let look = Look::new(pen.colors.ink);
    let area = next(BUTTON);
    let menu = Look {
        is_open: is_open(pen.view.menu.as_ref()),
        ..look
    };
    let name = pen.texts.get("menu.title");
    button(pen, Id::Menu, area, &symbols::DOTS_THREE, name, menu);
    let (is_running, is_alert, _) = files(pen);
    if settings.has_button("downloads") || is_running || is_alert {
        downloads(pen, next(BUTTON));
    }
    if settings.has_button("bookmarks") && !is_small {
        let name = pen.texts.get("newtab.bookmarks");
        let area = next(BUTTON);
        button(
            pen,
            Id::Column(Column::Bookmarks),
            area,
            &symbols::BOOKMARKS,
            name,
            look,
        );
    }
    if settings.has_button("reopen") && !is_small {
        let name = pen.texts.get("action.reopen-tab");
        let reopen = Look {
            is_disabled: !pen.state.tabs.can_reopen,
            ..look
        };
        let area = next(BUTTON);
        button(
            pen,
            Id::Column(Column::Reopen),
            area,
            &symbols::ARROW_COUNTER_CLOCKWISE,
            name,
            reopen,
        );
    }
    if settings.has_button("mullvad") || settings.mullvad {
        let width = 32.0
            + mode(pen)
                .1
                .map_or(0.0, |text| 6.0 + mullvad_text(pen, &text));
        mullvad(pen, next(width));
    }
    if let Some(name) = veil(pen) {
        let veil = Look {
            color: pen.colors.lamp,
            ..look
        };
        let area = next(BUTTON);
        button(pen, Id::Veil, area, &symbols::EYE_SLASH, name, veil);
    }
    x + GAP
}

fn mullvad_text(pen: &Pen<'_>, text: &str) -> f64 {
    pen.width(text, pen.plain(pen.colors.ink))
}

fn mullvad(pen: &mut Pen<'_>, area: Area) {
    let (status, text) = mode(pen);
    let colors = pen.colors;
    let area = area.middle(area.width, 32.0);
    let usual = pen.behind(Id::Mullvad, pen.view.mullvad.is_some());
    let (behind, color, icon) = match status {
        "connected" => (Some(colors.lamp_soft), colors.ink, colors.lamp),
        "checking" => (Some(colors.lamp_soft), colors.ink, colors.ink),
        "unreachable" => (Some(colors.danger_soft), colors.danger, colors.danger),
        _ => (usual, colors.ink, colors.ink),
    };
    if let Some(behind) = behind {
        pen.round(area, super::RADIUS, behind);
    }
    if status == "connected" {
        pen.ring(area, super::RADIUS, pen.line(), colors.lamp);
    }
    let place = Area::new(area.x + 6.0, area.y, 20.0, area.height);
    pen.symbol(&symbols::TUNNEL, place, 20.0, icon);
    if let Some(text) = text {
        let place = Area::new(
            place.right() + 6.0,
            area.y,
            area.right() - place.right() - 12.0,
            area.height,
        );
        pen.text(&text, place, pen.plain(color));
    }
    let name = pen.texts.get(&format!("mullvad.{status}"));
    pen.part(Id::Mullvad, area, Role::Button, name);
}

fn downloads(pen: &mut Pen<'_>, area: Area) {
    let (is_running, is_alert, name) = files(pen);
    pen.anchor = Some(area);
    let color = if is_alert {
        pen.colors.danger
    } else {
        pen.colors.ink
    };
    let look = Look {
        is_open: pen.view.list.is_some(),
        ..Look::new(color)
    };
    button(
        pen,
        Id::Downloads,
        area,
        &symbols::DOWNLOAD_SIMPLE,
        name,
        look,
    );
    if is_running {
        let track = Area::new(area.x + 7.0, area.bottom() - 6.0, 20.0, 3.0);
        pen.round(track, 1.5, pen.colors.line);
        let done = match progress(&pen.state.downloads) {
            Some(done) => Area::new(track.x, track.y, track.width * done, track.height),
            // Nobody knows how much is left: a light goes along the line.
            None => Area::new(
                track.x + 4.0 * f64::from(pen.beat()),
                track.y,
                8.0,
                track.height,
            ),
        };
        pen.round(done, 1.5, pen.colors.lamp);
    }
}

/// The three buttons of the window. The keyboard has other ways to do the same.
pub fn window_controls(pen: &mut Pen<'_>, area: Area) {
    let strength = pen.strength;
    pen.strength = if pen.state.window.focused { 1.0 } else { 0.6 };
    let one = area.width / 3.0;
    for (place, (id, icon, key)) in (0..).zip(window_ways(pen)) {
        let place = Area::new(area.x + f64::from(place) * one, area.y, one, area.height);
        let is_leaving = id == Id::Close && pen.view.hover == Some(id);
        let behind = pen.behind(id, false);
        if let Some(color) = if is_leaving { Some(CLOSE) } else { behind } {
            pen.fill(place, color);
        }
        let color = if is_leaving { WHITE } else { pen.colors.ink };
        pen.symbol(icon.symbol, place, 16.0, color);
        let name = pen.texts.get(key);
        pen.part(id, place, Role::Button, name);
    }
    pen.strength = strength;
}
