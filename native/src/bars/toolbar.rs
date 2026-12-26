//! Buttons around the address bar, and those of the window.

use super::{Look, address, controls, icon_button};
use crate::{
    art::{Icon, icons},
    downloads::failures,
    geometry::Area,
    menu::{Menu, MenuKind},
    mullvad,
    pen::{Ink, Pen, width},
    scene::{Id, Role},
    state::{Download, Kind},
    theme::{CLOSE, WHITE},
};

const BUTTON: f64 = 36.0;
const HEIGHT: f64 = 32.0;
const GAP: f64 = 2.0;

pub fn draw(pen: &mut Pen<'_>, bar: Area, has_controls: bool) {
    pen.fill(bar, pen.colors.mist);
    pen.part(Id::Drag, bar, Role::None, String::new());
    let strength = pen.strength;
    if !pen.state.window.focused {
        pen.strength = 0.6;
    }
    // Between the groups.
    let space = if pen.is_narrow { 6.0 } else { 12.0 };
    let start = bar.x + 8.0;
    let mut end = bar.right();
    if has_controls {
        let buttons = controls(pen);
        end -= buttons;
        window_controls(pen, Area::new(end, bar.y, buttons, bar.height));
        end -= space;
    } else {
        end -= 8.0;
    }
    let y = bar.y + (bar.height - HEIGHT) / 2.0;
    navigation(pen, start, y);
    let mullvad = mullvad_width(pen);
    let mut tools = mullvad + 2.0 * BUTTON + 2.0 * GAP;
    if pen.state.window.veil.is_some() {
        tools += BUTTON + GAP;
    }
    draw_tools(pen, end - tools, y, mullvad);
    pen.strength = strength;
    // The new tab page has its own field, larger.
    if pen
        .state
        .page
        .as_ref()
        .is_some_and(|page| page.kind == Kind::NewTab)
    {
        return;
    }
    let left = start + 3.0 * BUTTON + 2.0 * GAP + space;
    let content = bar.right() - bar.x - 8.0 - if has_controls { 0.0 } else { 8.0 };
    let cell = pen.cell();
    // In the middle of the bar. What appears on its right does not move its start.
    let margin = (((content / 2.0 - 504.0) / cell).floor() * cell).max(0.0);
    let room = (end - tools - space - left - margin).clamp(0.0, 760.0);
    let y = bar.y + (bar.height - address::HEIGHT) / 2.0;
    address::draw(pen, Area::new(left + margin, y, room, address::HEIGHT));
}

/// Back, forward and the button that loads the page again: what each one is, and whether it can be used.
pub fn ways(pen: &Pen<'_>) -> [(Id, &'static Icon, &'static str, bool); 3] {
    let page = pen
        .state
        .page
        .as_ref()
        .filter(|page| page.kind == Kind::Page);
    let (back, forward) = page.map_or((false, false), |page| {
        (page.can_go_back, page.can_go_forward)
    });
    let is_loading = page.is_some_and(|page| page.loading);
    let (icon, key) = if is_loading {
        (&icons::X, "nav.stop")
    } else {
        (&icons::ARROW_CLOCKWISE, "nav.reload")
    };
    [
        (Id::Back, &icons::ARROW_LEFT, "nav.back", back),
        (Id::Forward, &icons::ARROW_RIGHT, "nav.forward", forward),
        (Id::Reload, icon, key, page.is_some()),
    ]
}

fn navigation(pen: &mut Pen<'_>, x: f64, y: f64) {
    for (place, (id, icon, key, is_enabled)) in (0..).zip(ways(pen)) {
        let area = Area::new(x + f64::from(place) * (BUTTON + GAP), y, BUTTON, HEIGHT);
        let look = Look {
            is_disabled: !is_enabled,
            ..Look::default()
        };
        let name = pen.texts.get(key);
        icon_button(pen, id, area, icon, name, look);
    }
}

/// What the button of the Mullvad mode says: a state, and its short name when the mode is on.
pub fn mode(pen: &Pen<'_>) -> (&'static str, Option<String>) {
    let status = mullvad::status(pen.state);
    let name = (status != "off").then(|| pen.texts.get(&format!("mullvad.{status}-short")));
    (status, name)
}

/// The right side of the button of the Mullvad mode, and its middle, when it is on the screen.
pub fn before_downloads(pen: &Pen<'_>) -> Option<(f64, f64)> {
    let downloads = pen.anchor?;
    Some((downloads.x - GAP, downloads.y + downloads.height / 2.0))
}

fn mullvad_width(pen: &Pen<'_>) -> f64 {
    let text = mode(pen).1.filter(|_| !pen.is_narrow);
    let icon = 12.0 + pen.icon_side();
    text.map_or(icon, |text| icon + 6.0 + width(&text, crate::pen::SIZE))
}

/// What hides the window from the shared screens.
pub fn veil(pen: &Pen<'_>) -> Option<String> {
    let is_site = pen.state.window.veil.as_ref()? == "site";
    let key = if is_site { "veil.site" } else { "veil.window" };
    Some(pen.texts.get(key))
}

fn draw_tools(pen: &mut Pen<'_>, mut x: f64, y: f64, mullvad_width: f64) {
    if let Some(name) = veil(pen) {
        let look = Look {
            color: Some(pen.colors.lamp),
            ..Look::default()
        };
        icon_button(
            pen,
            Id::Veil,
            Area::new(x, y, BUTTON, HEIGHT),
            &icons::EYE_SLASH,
            name,
            look,
        );
        x += BUTTON + GAP;
    }
    mullvad_button(pen, Area::new(x, y, mullvad_width, HEIGHT));
    x += mullvad_width + GAP;
    downloads_button(pen, Area::new(x, y, BUTTON, HEIGHT));
    x += BUTTON + GAP;
    let name = pen.texts.get("menu.title");
    let look = Look {
        is_open: is_open(pen.view.menu.as_ref()),
        ..Look::default()
    };
    icon_button(
        pen,
        Id::Menu,
        Area::new(x, y, BUTTON, HEIGHT),
        &icons::DOTS_THREE,
        name,
        look,
    );
}

fn mullvad_button(pen: &mut Pen<'_>, area: Area) {
    let (status, text) = mode(pen);
    let name = pen.texts.get(&format!("mullvad.{status}"));
    let colors = pen.colors;
    let usual = pen.behind(Id::Mullvad, pen.view.mullvad.is_some());
    let (behind, color, icon) = match status {
        "connected" => (Some(colors.lamp_soft), colors.ink, colors.lamp),
        "checking" => (Some(colors.lamp_soft), colors.ink, colors.ink),
        "unreachable" => (Some(colors.danger_soft), colors.danger, colors.danger),
        _ if usual.is_some() => (usual, colors.ink, colors.ink),
        _ => (None, colors.ink_soft, colors.ink_soft),
    };
    if let Some(behind) = behind {
        pen.notched(area, behind);
    }
    if status == "connected" {
        pen.outline(area, colors.lamp);
    }
    pen.icon(
        &icons::TUNNEL,
        Area::new(area.x + 6.0, area.y, 24.0, area.height),
        icon,
    );
    if let Some(text) = text {
        let ink = Ink {
            weight: if status == "unreachable" {
                650
            } else {
                colors.weight
            },
            ..pen.ink(color)
        };
        let place = Area::new(
            area.x + BUTTON,
            area.y,
            area.width - BUTTON - 6.0,
            area.height,
        );
        pen.text(&text, place, ink);
    }
    // There is no place for the text.
    if status == "unreachable" && pen.is_narrow {
        warn(pen, area);
    }
    pen.part(Id::Mullvad, area, Role::Button, name);
    if pen.view.focus == Some(Id::Mullvad) {
        pen.focus(area);
    }
}

/// Whether files are on their way, whether the user must look at the list, and its name.
pub fn files(pen: &Pen<'_>) -> (bool, bool, String) {
    let has = |wanted: &str| pen.state.downloads.iter().any(|item| item.state == wanted);
    let (is_running, is_asking) = (has("running"), has("dangerous"));
    // A file was lost since the list was last open.
    let is_broken = failures(&pen.state.downloads).any(|id| !pen.view.known_failures.contains(&id));
    let name = pen.texts.get(if is_asking {
        "download.title-asking"
    } else if is_broken {
        "download.title-broken"
    } else {
        "download.title"
    });
    (is_running, is_asking || is_broken, name)
}

fn downloads_button(pen: &mut Pen<'_>, area: Area) {
    let (is_running, is_alert, name) = files(pen);
    pen.anchor = Some(area);
    let color = if is_alert {
        Some(pen.colors.danger)
    } else {
        is_running.then_some(pen.colors.ink)
    };
    let look = Look {
        color,
        is_open: pen.view.list.is_some(),
        ..Look::default()
    };
    icon_button(
        pen,
        Id::Downloads,
        area,
        &icons::DOWNLOAD_SIMPLE,
        name,
        look,
    );
    if is_alert {
        warn(pen, area);
    }
    if is_running {
        let done = progress(&pen.state.downloads);
        blocks(pen, Area::new(area.x, area.bottom(), area.width, 0.0), done);
    }
}

/// With the colors that the user chose for the whole system, an alert has no color of its own: a border says it.
fn warn(pen: &mut Pen<'_>, button: Area) {
    let colors = pen.colors;
    if colors.danger == colors.ink {
        pen.outline(button, colors.danger);
    }
}

/// What is done by all the downloads that run, when all of them know their size.
pub fn progress(downloads: &[Download]) -> Option<f64> {
    let running = || downloads.iter().filter(|item| item.state == "running");
    let total = running().map(|item| item.total.filter(|&total| total > 0.0));
    let total = total.sum::<Option<f64>>()?;
    let received: f64 = running().map(|item| item.received).sum();
    Some((received / total).clamp(0.0, 1.0))
}

/// Four blocks. One is always lit and one never is, as they are only there during a download.
fn blocks(pen: &mut Pen<'_>, under: Area, done: Option<f64>) {
    let cell = pen.cell();
    let lit = match done {
        Some(done) => ((done * 4.0).round() as u32).clamp(1, 3),
        // Nobody knows how much is left: a light goes along the blocks.
        None => 0,
    };
    let beat = done.is_none().then(|| pen.beat());
    for block in 0..4 {
        let is_lit = block < lit || beat == Some(block);
        let color = if is_lit {
            pen.colors.lamp
        } else {
            pen.colors.line
        };
        let x = under.x + cell + f64::from(block) * 4.0 * cell;
        pen.fill(
            Area::new(x, under.y - 2.0 * cell, 3.0 * cell, 2.0 * cell),
            color,
        );
    }
}

/// The three buttons of the window. The keyboard has other ways to do the same.
pub fn window_ways(pen: &Pen<'_>) -> [(Id, &'static Icon, &'static str); 3] {
    let (icon, key) = if pen.state.window.maximized {
        (&icons::SMALL_COPY, "window.restore")
    } else {
        (&icons::SMALL_SQUARE, "window.maximize")
    };
    [
        (Id::Minimize, &icons::SMALL_MINUS, "window.minimize"),
        (Id::Maximize, icon, key),
        (Id::Close, &icons::SMALL_X, "window.close"),
    ]
}

pub fn window_controls(pen: &mut Pen<'_>, area: Area) {
    let strength = pen.strength;
    pen.strength = if pen.state.window.focused { 1.0 } else { 0.6 };
    for (place, (id, icon, key)) in (0..).zip(window_ways(pen)) {
        let one = area.width / 3.0;
        let place = Area::new(area.x + f64::from(place) * one, area.y, one, area.height);
        let is_leaving = id == Id::Close && pen.view.hover == Some(id);
        if is_leaving {
            pen.fill(place, CLOSE);
        } else if let Some(color) = pen.behind(id, false) {
            pen.fill(place, color);
        }
        pen.icon(icon, place, if is_leaving { WHITE } else { pen.colors.ink });
        let name = pen.texts.get(key);
        pen.part(id, place, Role::Button, name);
    }
    pen.strength = strength;
}

/// The main menu is there: its button stays pressed.
pub fn is_open(menu: Option<&Menu>) -> bool {
    menu.is_some_and(|menu| menu.kind == MenuKind::Main)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_progress_is_the_one_of_all_the_files() {
        let item = |state: &str, received, total| Download {
            state: state.to_owned(),
            received,
            total,
            ..Download::default()
        };
        let known = [
            item("running", 10.0, Some(20.0)),
            item("running", 20.0, Some(100.0)),
            item("done", 5.0, None),
        ];
        assert_eq!(progress(&known), Some(0.25));
        assert_eq!(progress(&[item("running", 10.0, None)]), None);
    }
}
