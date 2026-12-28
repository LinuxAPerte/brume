//! What a tab looks like, next to the list where the user chooses one.

use super::icons;
use crate::{
    bars::{
        address::{host_of, title_of},
        controls::frame,
    },
    geometry::Area,
    pen::Pen,
    scene::Id,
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

/// The card next to the column: its width, the space around what it holds, and the one before it.
const CARD: f64 = 280.0;
const PADDING: f64 = 12.0;
const BESIDE: f64 = 6.0;
/// The width of its picture for a height of 1.
const SHAPE: f64 = 1.52;
/// The room that it keeps under its top, at the bottom of the window.
const LOWEST: f64 = 300.0;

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
    ABOVE + TILE.1 + SPACE + lines(tab)
}

fn lines(tab: &Tab) -> f64 {
    let lines = 1 + usize::from(site(tab).is_some()) + usize::from(tab.sleep == "closed");
    lines as f64 * (LINE + GAP)
}

/// Draws it on the right of `area`.
pub fn draw(pen: &mut Pen<'_>, area: Area, tab: &Tab, title: &str) {
    let left = area.right() - SIDE - TILE.0;
    let tile = Area::new(left, area.y + ABOVE, TILE.0, TILE.1);
    figure(pen, tile, tab, title);
}

/// The place of its picture, in this width.
pub fn tile(x: f64, y: f64, width: f64) -> Area {
    Area::new(x, y, width, (width / SHAPE).round())
}

/// The picture and what is written under it, in the width of the card of a group.
pub fn card_height(tab: &Tab) -> f64 {
    tile(0.0, 0.0, CARD).height + SPACE + lines(tab)
}

/// The card of a tab next to the column, whose line has this top. Returns the place that it takes.
pub fn card(pen: &mut Pen<'_>, page: Area, top: f64, tab: &Tab) -> Area {
    let edge = PADDING + pen.edge();
    let wide = CARD - 2.0 * edge;
    let tile = tile(page.x + BESIDE + edge, 0.0, wide);
    let height = tile.height + SPACE + lines(tab) - GAP + 2.0 * edge;
    let top = top.min(pen.height - LOWEST).max(0.0);
    let all = Area::new(page.x + BESIDE, top, CARD, height);
    let place = frame(pen, all, Id::TabLook);
    let title = title_of(tab, pen.texts);
    let tile = Area {
        y: all.y + edge,
        ..tile
    };
    figure(pen, tile, tab, &title);
    place
}

pub fn figure(pen: &mut Pen<'_>, tile: Area, tab: &Tab, title: &str) {
    let colors = pen.colors;
    let site = site(tab);
    let place = pen.units.rect(tile);
    let size = (place.width(), place.height());
    let picture =
        picture(tab).and_then(|version| pen.gallery.look.covering((tab.id, version), size));
    if let Some(picture) = picture {
        let frame = Some(pen.shape(tile, RADIUS));
        pen.framed_picture(&picture, (tile.x, tile.y), 1, (frame, false));
    } else {
        pen.lined(tile, RADIUS, colors.line, colors.inside);
        let middle = tile.middle(tile.width, icons::CARD.site + 8.0 + LINE);
        let sign = Area {
            height: icons::CARD.site,
            ..middle
        };
        icons::tab(pen, tab, sign, icons::CARD, colors.ink_soft);
        if let Some(site) = &site {
            let ink = pen.plain(colors.ink_soft).sized(12.5);
            let wide = pen.width(site, ink).min(tile.width - 2.0 * SPACE);
            let line = Area::new(tile.x, middle.bottom() - LINE, tile.width, LINE);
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
    let mut line = Area::new(tile.x + 2.0, tile.bottom() + SPACE, tile.width - 4.0, LINE);
    for (text, ink) in lines {
        if let Some(text) = text {
            let text = pen.fitting(&text, line.width, ink);
            pen.text(&text, line, ink);
            line.y += LINE + GAP;
        }
    }
}
