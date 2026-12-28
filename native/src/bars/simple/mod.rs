//! The bars of the simple style: one over the whole window, a column under it, and the page as a card. The lengths are those
//! of `ui/css/simple`.

mod address;
pub mod column;
pub mod group_list;
pub mod groups;
mod icons;
pub mod look_at;
pub mod newtab;
mod offer;
mod pins;
pub mod results;
mod row;
mod strip;
mod toolbar;

use crate::{
    art::Symbol,
    brush::{RADIUS, RADIUS_LARGE},
    geometry::Area,
    pen::Pen,
    scene::{Id, Role},
    theme::Color,
};

/// Height of the bar over the column, and of the same bar under the tabs.
const BAR: f64 = 56.0;
const BAR_UNDER: f64 = 48.0;
/// Around the page.
const MARGIN: f64 = 10.0;
/// Widest window whose column only has its icons.
const SMALL: f64 = 640.0;

/// Draws the bars and returns the place that they leave to the page.
pub fn draw(pen: &mut Pen<'_>, width: f64, height: f64) -> Area {
    pen.fill(Area::new(0.0, 0.0, width, height), pen.colors.mist);
    if pen.state.settings.is_vertical() {
        let side = column::width(pen);
        toolbar::draw(pen, Area::new(0.0, 0.0, width, BAR), Some(side));
        column::draw(pen, Area::new(0.0, BAR, side, height - BAR));
        return Area::new(side, BAR, width - side - MARGIN, height - BAR - MARGIN);
    }
    strip::draw(pen, width);
    let strip = strip::height(pen.state);
    toolbar::draw(pen, Area::new(0.0, strip, width, BAR_UNDER), None);
    let top = strip + BAR_UNDER;
    Area::new(MARGIN, top, width - 2.0 * MARGIN, height - top - MARGIN)
}

/// Draws the card of the page and returns what is inside its line. It cuts the pictures of the page.
pub fn card(pen: &mut Pen<'_>, area: Area) -> Area {
    let former = pen.clip;
    // The bars are above its shadow.
    let seen = Area::new(area.x, area.y, pen.width - area.x, pen.height - area.y);
    pen.clip.area = pen.units.rect(seen);
    pen.shadow(area, RADIUS_LARGE, 4.0, 18.0);
    pen.clip = former;
    let line = pen.line();
    pen.ring(area, RADIUS_LARGE, line, pen.colors.line);
    let inside = area.inside(line);
    pen.round(inside, RADIUS_LARGE - 1.0, pen.colors.surface);
    pen.frame = Some(pen.shape(inside, RADIUS_LARGE - 1.0));
    inside
}

/// How a button made of an icon looks.
#[derive(Clone, Copy)]
struct Look {
    color: Color,
    /// Of the icon.
    side: f64,
    radius: f64,
    is_open: bool,
    is_disabled: bool,
}

impl Look {
    fn new(color: Color) -> Self {
        Self {
            color,
            side: 20.0,
            radius: RADIUS,
            is_open: false,
            is_disabled: false,
        }
    }
}

fn button(
    pen: &mut Pen<'_>,
    id: Id,
    area: Area,
    symbol: &'static Symbol,
    name: String,
    look: Look,
) {
    let behind = pen.behind(id, look.is_open).filter(|_| !look.is_disabled);
    if let Some(color) = behind {
        pen.round(area, look.radius, color);
    }
    let strength = pen.strength;
    if look.is_disabled {
        pen.strength *= 0.35;
    }
    pen.symbol(symbol, area, look.side, look.color);
    pen.strength = strength;
    pen.part(id, area, Role::Button, name).is_enabled = !look.is_disabled;
}

/// A button made of a word.
fn key(pen: &mut Pen<'_>, id: Id, (x, y): (f64, f64), name: &str) {
    let ink = pen.plain(pen.colors.ink).weighing(600);
    let letters = pen.width(name, ink);
    let area = Area::new(x, y, letters + 30.0, 34.0);
    pen.round(area, RADIUS, pen.colors.lifted);
    if let Some(color) = pen.behind(id, false) {
        pen.round(area, RADIUS, color);
    }
    pen.ring(area, RADIUS, pen.line(), pen.colors.line_strong);
    pen.text(name, area.middle(letters, area.height), ink);
    pen.part(id, area, Role::Button, name.to_owned());
}
