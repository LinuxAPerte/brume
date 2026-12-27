//! The tabs at the top, over the bar.

use super::{RADIUS, groups, row, toolbar};
use crate::{
    bars::tabs::{scroll, widths},
    canvas::Clip,
    geometry::Area,
    pen::Pen,
    scene::{Id, Role},
    state::{Group, State, Tab},
};

const LEFT: f64 = 10.0;
const GAP: f64 = 2.0;
const CONTROLS: f64 = 138.0;

enum Piece<'a> {
    Tag(&'a Group, f64),
    /// With the colour of its group.
    Tab(&'a Tab, Option<usize>),
}

pub fn height(state: &State) -> f64 {
    state.settings.tab_height + 10.0
}

/// The pinned tabs, each group after its tag, then the other tabs.
fn pieces<'a>(pen: &mut Pen<'a>) -> Vec<Piece<'a>> {
    let tabs = &pen.state.tabs;
    let pinned = tabs.list.iter().filter(|tab| tab.pin.is_some());
    let mut pieces: Vec<_> = pinned.map(|tab| Piece::Tab(tab, None)).collect();
    for group in &tabs.groups {
        pieces.push(Piece::Tag(group, groups::tag_width(pen, group)));
        let shown = tabs.shown_in(group);
        pieces.extend(shown.map(|tab| Piece::Tab(tab, Some(group.colour))));
    }
    pieces.extend(tabs.in_group(None).map(|tab| Piece::Tab(tab, None)));
    pieces
}

pub fn draw(pen: &mut Pen<'_>, width: f64) {
    let height = height(pen.state);
    let side = pen.state.settings.tab_height;
    let bar = Area::new(0.0, 0.0, width, height);
    pen.part(Id::Drag, bar, Role::None, String::new());
    let in_use = pen.state.tabs.active;
    let pieces = pieces(pen);
    let is_tab = |piece: &&Piece<'_>| matches!(piece, Piece::Tab(..));
    let count = pieces.iter().filter(is_tab).count();
    let tags = pieces.iter().map(|piece| match piece {
        Piece::Tag(_, width) => *width,
        Piece::Tab(..) => 0.0,
    });
    let taken = tags.sum::<f64>() + GAP * pieces.len().saturating_sub(1) as f64;
    // The button for a new tab, a place to take the window, and its buttons.
    let room = (width - 2.0 * LEFT - 40.0 - 32.0 - CONTROLS).max(0.0);
    let (other, widest) = widths(count, room - taken);
    let size = |piece: &Piece<'_>| match piece {
        Piece::Tag(_, width) => *width,
        Piece::Tab(tab, _) if in_use == Some(tab.id) => widest,
        Piece::Tab(..) => other,
    };
    let mut whole = -GAP;
    let mut place = None;
    for piece in &pieces {
        let start = whole + GAP;
        whole = start + size(piece);
        if matches!(piece, Piece::Tab(tab, _) if in_use == Some(tab.id)) {
            place = Some((start, whole));
        }
    }
    let shown = whole.min(room);
    let scroll = scroll(pen, whole, shown, place);
    let former = pen.clip;
    let fade = |is_cut: bool| if is_cut { pen.units.pixels(32.0) } else { 0 };
    pen.clip = Clip {
        area: pen.units.rect(Area::new(LEFT, 0.0, shown, height)),
        fade_left: fade(scroll > 0.5),
        fade_right: fade(whole - shown - scroll > 0.5),
    };
    let y = (height - side) / 2.0;
    let mut x = LEFT - scroll;
    for piece in &pieces {
        let area = Area::new(x, y, size(piece), side);
        x += area.width + GAP;
        let (tab, group) = match *piece {
            Piece::Tag(group, _) => {
                groups::tag(pen, group, area);
                continue;
            }
            Piece::Tab(tab, group) => (tab, group),
        };
        let is_active = in_use == Some(tab.id);
        let color = row::background(pen, tab, area, RADIUS);
        if let Some(colour) = group {
            groups::under(pen, colour, area, is_active);
        } else if is_active {
            let light = Area::new(area.x + 10.0, area.bottom() - 3.0, area.width - 20.0, 3.0);
            pen.round(light, 2.0, pen.colors.lamp);
        }
        row::content(pen, tab, area, color);
    }
    pen.clip = former;
    let button = Area::new(LEFT + shown + 4.0, y, 36.0, side);
    row::new_tab(pen, button, false);
    let controls = Area::new(width - CONTROLS, 0.0, CONTROLS, side + 4.0);
    toolbar::window_controls(pen, controls);
}
