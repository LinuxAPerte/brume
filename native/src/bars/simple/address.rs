//! The address of the page, in a round field.

use super::{Look, button, newtab::SEARCH_SIZE};
use crate::{
    art::{Symbol, icons::symbols},
    bars::address::{connection, is_form_open, parts, shield, star, zoom},
    brush::SIZE,
    geometry::Area,
    pen::{Ink, Pen},
    scene::{Id, Role},
    state::{Kind, Page},
    vault,
};

pub const HEIGHT: f64 = 36.0;
const RADIUS: f64 = 9.0;
/// Of the buttons inside.
const INNER: f64 = 7.0;
const CHIP: f64 = 28.0;
/// Around the text of the address.
const SIDE: f64 = 6.0;
/// Narrowest field where a risk is written.
const READABLE: f64 = 320.0;

pub fn draw(pen: &mut Pen<'_>, area: Area) {
    let colors = pen.colors;
    pen.field = Some(area);
    let is_typing = pen.view.typing.is_some();
    let is_hovered = matches!(
        pen.view.hover,
        Some(Id::Site | Id::Address | Id::Zoom | Id::Blocked | Id::Logins | Id::Bookmark)
    );
    let behind = if is_typing {
        colors.surface
    } else if is_hovered {
        colors.press
    } else {
        colors.field
    };
    pen.round(area, RADIUS, behind);
    if is_typing {
        // One half inside, one half around.
        pen.ring(area.inside(-1.0), RADIUS + 1.0, 2.0, colors.lamp);
    }
    let state = pen.state;
    let name = pen.texts.get("address.label");
    let Some(page) = state.page.as_ref().filter(|page| page.kind == Kind::Page) else {
        let icon = Area::new(area.x + 12.0, area.y, 20.0, area.height);
        pen.symbol(&symbols::MAGNIFYING_GLASS, icon, 20.0, colors.ink_soft);
        let start = icon.right() + 6.0;
        let field = Area::new(start, area.y, area.right() - start, area.height);
        pen.part(Id::Address, field, Role::Field, name);
        if !is_typing {
            let text = pen.texts.get("address.placeholder");
            let ink = pen.plain(colors.ink_soft);
            pen.text(&text, beside(field), ink);
        }
        return;
    };
    let left = site_button(pen, page, area);
    let right = chips(pen, page, area);
    let field = Area::new(left, area.y, (right - left).max(0.0), area.height);
    let part = pen.part(Id::Address, field, Role::Field, name);
    part.value.clone_from(&page.url);
    if !is_typing {
        readable(pen, page, beside(field));
    }
}

/// The same in the middle of a new tab, larger.
pub fn search(pen: &mut Pen<'_>, area: Area) {
    let colors = pen.colors;
    pen.field = Some(area);
    pen.round(area, 14.0, colors.inside);
    let is_typing = pen.view.typing.is_some();
    if is_typing {
        pen.ring(area.inside(-1.0), 15.0, 2.0, colors.lamp);
    } else {
        pen.ring(area, 14.0, pen.line(), colors.line);
    }
    let icon = Area::new(area.x + 21.0, area.y, 20.0, area.height);
    pen.symbol(&symbols::MAGNIFYING_GLASS, icon, 20.0, colors.ink_soft);
    let start = icon.right() + 14.0 - SIDE;
    let field = Area::new(
        start,
        area.y + 4.0,
        area.right() - 15.0 - start,
        area.height - 8.0,
    );
    let name = pen.texts.get("address.placeholder");
    if !is_typing {
        let ink = pen.plain(colors.ink_soft).sized(SEARCH_SIZE);
        pen.text(&name, beside(field), ink);
    }
    pen.part(Id::Search, field, Role::Field, name);
}

fn beside(field: Area) -> Area {
    Area::new(
        field.x + SIDE,
        field.y,
        field.width - 2.0 * SIDE,
        field.height,
    )
}

/// How the small texts of the bar are written.
fn small(pen: &Pen<'_>) -> Ink {
    pen.plain(pen.colors.ink_soft).sized(12.5).weighing(550)
}

/// Returns where it ends.
fn site_button(pen: &mut Pen<'_>, page: &Page, inside: Area) -> f64 {
    let (icon, key, warning) = connection(page);
    let color = if warning.is_some() {
        pen.colors.danger
    } else {
        pen.colors.ink_soft
    };
    let text = warning
        .filter(|_| inside.width > READABLE)
        .map(|warning| pen.texts.get(warning));
    let name = format!("{}. {}", pen.texts.get(key), pen.texts.get("site.open"));
    let chip = Chip {
        symbol: Some(icon.symbol),
        text,
        color,
        is_open: pen.view.site.is_some(),
    };
    let width = chip.width(pen);
    let area = Area::new(inside.x + SIDE, inside.y, width, inside.height);
    chip.draw(pen, Id::Site, area.middle(width, CHIP), name);
    area.right()
}

/// What is known about the page, on the right. Returns where it starts.
fn chips(pen: &mut Pen<'_>, page: &Page, inside: Area) -> f64 {
    let mut end = inside.right();
    let mut next = |width: f64, height: f64, margin: f64| {
        end -= width + margin;
        Area::new(end, inside.y, width, inside.height).middle(width, height)
    };
    let look = Look {
        radius: INNER,
        ..Look::new(pen.colors.ink_soft)
    };
    let (icon, key) = star(page);
    let shown = Look {
        color: page
            .bookmark
            .map_or(pen.colors.ink_soft, |_| pen.colors.lamp),
        is_open: is_form_open(pen),
        ..look
    };
    let name = pen.texts.get(key);
    let area = next(30.0, 30.0, 3.0);
    button(pen, Id::Bookmark, area, icon.symbol, name, shown);
    if vault::accounts(pen.state).next().is_some() {
        let shown = Look {
            is_open: pen.view.accounts.is_some(),
            ..look
        };
        let name = pen.texts.get("vault.open");
        let area = next(30.0, 30.0, 3.0);
        button(pen, Id::Logins, area, &symbols::KEY, name, shown);
    }
    let (icon, name, text, is_off) = shield(pen, page);
    let chip = Chip {
        symbol: Some(icon.symbol),
        text,
        color: if is_off {
            pen.colors.danger
        } else {
            pen.colors.ink_soft
        },
        is_open: false,
    };
    let area = next(chip.width(pen), CHIP, 0.0);
    chip.draw(pen, Id::Blocked, area, name);
    if let Some(text) = zoom(pen, page) {
        let chip = Chip {
            symbol: None,
            text: Some(text),
            color: pen.colors.ink_soft,
            is_open: false,
        };
        let name = pen.texts.get("zoom.reset");
        let area = next(chip.width(pen), CHIP, 0.0);
        chip.draw(pen, Id::Zoom, area, name);
    }
    end
}

/// A small button with an icon, a text or both.
struct Chip {
    symbol: Option<&'static Symbol>,
    text: Option<String>,
    color: u32,
    is_open: bool,
}

impl Chip {
    fn width(&self, pen: &Pen<'_>) -> f64 {
        let text = self.text.as_ref();
        let letters = text.map_or(0.0, |text| pen.width(text, small(pen)));
        2.0 * SIDE + self.picture() + letters
    }

    /// Room of the icon, with what is between it and the text.
    fn picture(&self) -> f64 {
        match (&self.symbol, &self.text) {
            (Some(_), Some(_)) => 24.0,
            (Some(_), None) => 20.0,
            _ => 0.0,
        }
    }

    fn draw(self, pen: &mut Pen<'_>, id: Id, area: Area, name: String) {
        if let Some(color) = pen.behind(id, self.is_open) {
            pen.round(area, INNER, color);
        }
        if let Some(symbol) = self.symbol {
            let place = Area::new(area.x + SIDE, area.y, 20.0, area.height);
            pen.symbol(symbol, place, 20.0, self.color);
        }
        let start = area.x + SIDE + self.picture();
        if let Some(text) = self.text {
            let ink = Ink {
                color: self.color,
                ..small(pen)
            };
            let place = Area::new(start, area.y, area.right() - SIDE - start, area.height);
            pen.text(&text, place, ink);
        }
        pen.part(id, area, Role::Button, name);
    }
}

/// The address with its site standing out, the last part to be cut.
fn readable(pen: &mut Pen<'_>, page: &Page, area: Area) {
    let soft = pen.plain(pen.colors.ink_soft);
    let (start, site, rest) = parts(&page.url, page.site.as_deref());
    if site.is_empty() {
        return pen.text(&page.url, area, soft);
    }
    let strong = pen.plain(pen.colors.ink).sized(SIZE).weighing(500);
    let middle = pen.width(site, strong).min(area.width);
    // The end gives up its place first, then what is before the site.
    let first = pen.width(start, soft).min(area.width - middle);
    let last = (area.width - middle - first).max(0.0);
    let ink = Ink {
        is_cut_left: true,
        ..soft
    };
    let mut x = area.x;
    for (text, width, ink) in [
        (start, first, ink),
        (site, middle, strong),
        (rest, last, soft),
    ] {
        pen.text(text, Area::new(x, area.y, width, area.height), ink);
        x += width;
    }
}
