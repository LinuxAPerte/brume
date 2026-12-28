//! The frame around the page: the tabs, the toolbar and the buttons of the window.

mod address;
mod bookmark;
mod bubble;
mod companion;
mod controls;
mod downloads;
mod file;
mod find;
mod fullscreen;
mod menus;
mod mullvad;
mod newtab;
mod notices;
pub mod palette;
mod picture;
mod questions;
pub mod results;
pub mod simple;
mod site;
mod tabs;
mod toolbar;
mod vault;

pub use address::{host_of, short};
pub use companion::mood;
pub use newtab::SEARCH_SIZE;

use crate::{
    art::Icon,
    geometry::Area,
    menu,
    pen::Pen,
    scene::{Id, Role},
    state::Kind,
    suggest,
    theme::Color,
};

/// Height of the toolbar.
const BAR: f64 = 48.0;
/// Height of the tabs at the top.
const STRIP: f64 = 44.0;
/// Widest window whose bars are packed.
pub const NARROW: f64 = 860.0;

/// Width of the three buttons of the window.
fn controls(pen: &Pen<'_>) -> f64 {
    if pen.is_narrow { 120.0 } else { 132.0 }
}

/// Draws the bars and returns the place that they leave to the page.
pub fn draw(pen: &mut Pen<'_>, width: f64, height: f64) -> Area {
    if pen.state.window.fullscreen {
        let whole = Area::new(0.0, 0.0, width, height);
        let top = pen
            .view
            .find
            .as_ref()
            .map(|find| find::draw(pen, whole, find));
        let top = top.unwrap_or_default();
        return Area::new(0.0, top, width, height - top);
    }
    let is_simple = pen.state.settings.is_simple();
    let room = if is_simple {
        simple::draw(pen, width, height)
    } else {
        cells(pen, width, height)
    };
    if !pen.state.window.maximized {
        pen.part(
            Id::TopEdge,
            Area::new(0.0, 0.0, width, 4.0),
            Role::None,
            String::new(),
        );
    }
    let (left, width, mut top) = (room.x, room.width, room.y);
    let height = room.bottom();
    let shown = pen.state.page.as_ref().map(|page| page.kind);
    if shown == Some(Kind::Page) {
        if let Some(find) = &pen.view.find {
            let place = Area::new(left, top, width, height - top);
            top += find::draw(pen, place, find);
        }
        if let Some(bubble) = pen
            .state
            .page
            .as_ref()
            .and_then(|page| page.bubble.as_ref())
        {
            let place = Area::new(left, top, width, height - top);
            top += bubble::draw(pen, place, bubble);
        }
        top += notices::docked(pen, Area::new(left, top, width, height - top));
    }
    let mut page = Area::new(left, top, width, height - top);
    if is_simple {
        page = simple::card(pen, page);
    } else {
        pen.fill(page, pen.colors.surface);
    }
    if shown == Some(Kind::NewTab) {
        if is_simple {
            simple::newtab::draw(pen, page);
        } else {
            newtab::draw(pen, page);
        }
    }
    picture::draw(pen, page);
    if shown != Some(Kind::Page) {
        notices::floating(pen, page);
    }
    page
}

/// The bars of the style in cells, with the line between them and the place that they leave.
fn cells(pen: &mut Pen<'_>, width: f64, height: f64) -> Area {
    let cell = pen.cell();
    let (left, top) = if pen.state.settings.is_vertical() {
        let side = tabs::sidebar(pen, height);
        toolbar::draw(pen, Area::new(side, 0.0, width - side, BAR), true);
        pen.fill(Area::new(side, BAR, cell, height - BAR), pen.colors.line);
        (side + cell, BAR)
    } else {
        tabs::strip(pen, width);
        toolbar::draw(pen, Area::new(0.0, STRIP, width, BAR), false);
        (0.0, STRIP + BAR)
    };
    pen.fill(Area::new(left, top, width - left, cell), pen.colors.line);
    let top = top + cell;
    Area::new(left, top, width - left, height - top)
}

/// Draws what is above the page, and returns its place.
pub fn panel(pen: &mut Pen<'_>, page: Area) -> Option<Area> {
    let notice = fullscreen::draw(pen);
    // Only what is in the page is cut by it.
    let frame = pen.frame.take();
    let open = open_panel(pen, page).or_else(|| {
        pen.frame = frame;
        picture::above(pen, page)
    });
    let open = open.or_else(|| {
        pen.frame = None;
        if let Some(list) = &pen.view.group {
            return simple::group_list::draw(pen, list);
        }
        let (id, top) = pen.view.look?;
        let tab = pen.state.tabs.list.iter().find(|tab| tab.id == id)?;
        let top = f64::from(top) / pen.units.scale;
        Some(simple::look_at::card(pen, page, top, tab))
    });
    match (notice, open) {
        (Some(notice), Some(open)) => Some(notice.around(open)),
        (notice, open) => notice.or(open),
    }
}

/// What the user opened, or what is asked.
fn open_panel(pen: &mut Pen<'_>, page: Area) -> Option<Area> {
    if let Some(asking) = &pen.view.asking {
        return Some(questions::draw(pen, asking, page));
    }
    if let Some(menu) = &pen.view.menu {
        let lines = menu::lines(pen.state, menu, pen.texts);
        return Some(menus::draw(pen, menu, &lines));
    }
    if let Some(list) = &pen.view.list {
        return Some(downloads::draw(pen, list, page));
    }
    if let Some(form) = &pen.view.form {
        return Some(bookmark::draw(pen, form, page));
    }
    if let Some(panel) = &pen.view.site {
        return Some(site::draw(pen, panel, page));
    }
    if let Some(panel) = &pen.view.accounts {
        return Some(vault::draw(pen, panel, page));
    }
    if let Some(panel) = &pen.view.mullvad {
        return Some(mullvad::draw(pen, panel, page));
    }
    if let Some(palette) = &pen.view.palette {
        return Some(palette::draw(pen, palette));
    }
    let typing = pen.view.typing.as_ref()?;
    let found = suggest::results(pen.state, typing, pen.texts);
    if found.is_empty() {
        return None;
    }
    Some(results::draw(pen, pen.field?, &found, typing.current))
}

/// How a button made of an icon looks.
#[derive(Clone, Copy, Default)]
struct Look {
    is_disabled: bool,
    /// Its panel is open.
    is_open: bool,
    /// Another colour than the usual one.
    color: Option<Color>,
}

fn icon_button(
    pen: &mut Pen<'_>,
    id: Id,
    area: Area,
    icon: &'static Icon,
    name: String,
    look: Look,
) {
    let behind = pen.behind(id, look.is_open).filter(|_| !look.is_disabled);
    if let Some(color) = behind {
        pen.notched(area, color);
    }
    let usual = if behind.is_some() {
        pen.colors.ink
    } else {
        pen.colors.ink_soft
    };
    let strength = pen.strength;
    if look.is_disabled {
        pen.strength *= 0.35;
    }
    pen.icon(icon, area, look.color.unwrap_or(usual));
    pen.strength = strength;
    pen.part(id, area, Role::Button, name).is_enabled = !look.is_disabled;
    if pen.view.focus == Some(id) {
        pen.focus(area);
    }
}
