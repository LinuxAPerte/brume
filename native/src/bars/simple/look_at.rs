//! What a tab looks like, next to the list where the user chooses one.

use super::icons;
use crate::{
    bars::address::host_of,
    geometry::Area,
    pen::Pen,
    state::{Kind, Tab},
};

/// The room that it takes from the list, and the narrowest window that has it.
pub const WIDE: f64 = 308.0;
pub const LEAST_WINDOW: f64 = 760.0;
const TILE: (f64, f64) = (276.0, 200.0);
const ABOVE: f64 = 26.0;
/// On its right.
const SIDE: f64 = 16.0;
const RADIUS: f64 = 9.0;
/// Between the picture and the title, and between two lines.
const SPACE: f64 = 12.0;
const GAP: f64 = 3.0;
const LINE: f64 = 20.0;

/// The site, unless the tab has none or hides it.
fn site(tab: &Tab) -> Option<String> {
    let host = host_of(&tab.url);
    let host = host.strip_prefix("www.").unwrap_or(&host);
    (tab.kind == Kind::Page && !tab.veiled).then(|| host.to_owned())
}

/// The version of its picture, unless the tab hides it.
pub fn picture(tab: &Tab) -> Option<u32> {
    tab.picture.filter(|_| !tab.veiled)
}

pub fn height(tab: &Tab) -> f64 {
    let lines = 1 + usize::from(site(tab).is_some()) + usize::from(tab.sleep == "closed");
    ABOVE + TILE.1 + SPACE + lines as f64 * (LINE + GAP)
}

/// Draws it on the right of `area`.
pub fn draw(pen: &mut Pen<'_>, area: Area, tab: &Tab, title: &str) {
    let colors = pen.colors;
    let site = site(tab);
    let left = area.right() - SIDE - TILE.0;
    let tile = Area::new(left, area.y + ABOVE, TILE.0, TILE.1);
    let place = pen.units.rect(tile);
    let size = (place.width(), place.height());
    let picture =
        picture(tab).and_then(|version| pen.gallery.look.covering((tab.id, version), size));
    if let Some(picture) = picture {
        let frame = Some(pen.shape(tile, RADIUS));
        pen.framed_picture(&picture, (tile.x, tile.y), 1, (frame, false));
    } else {
        pen.lined(tile, RADIUS, colors.line, colors.inside);
        let middle = tile.middle(TILE.0, icons::CARD.site + 8.0 + LINE);
        let sign = Area {
            height: icons::CARD.site,
            ..middle
        };
        icons::tab(pen, tab, sign, icons::CARD, colors.ink_soft);
        if let Some(site) = &site {
            let ink = pen.plain(colors.ink_soft).sized(12.5);
            let wide = pen.width(site, ink).min(TILE.0 - 2.0 * SPACE);
            let line = Area::new(tile.x, middle.bottom() - LINE, TILE.0, LINE);
            pen.text(site, line.middle(wide, LINE), ink);
        }
    }
    let strong = pen.plain(colors.ink).sized(14.0).weighing(600);
    let soft = pen.plain(colors.ink_soft);
    let asleep = (tab.sleep == "closed").then(|| pen.texts.get("tab.is-asleep"));
    let lines = [
        (Some(title.to_owned()), strong),
        (site, soft),
        (asleep, soft),
    ];
    let mut line = Area::new(tile.x + 2.0, tile.bottom() + SPACE, TILE.0 - 4.0, LINE);
    for (text, ink) in lines {
        if let Some(text) = text {
            let text = pen.fitting(&text, line.width, ink);
            pen.text(&text, line, ink);
            line.y += LINE + GAP;
        }
    }
}
