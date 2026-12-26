//! The command palette, in the middle of the window: a field, and what is found under it.

use super::{
    controls::{frame, scroll_mark},
    results::{ROW, row},
    simple::{self, look_at},
};
use crate::{
    art::icons,
    canvas::Clip,
    fonts::TITLE,
    geometry::Area,
    palette::{Palette, chosen, groups},
    pen::{Ink, LINE, Pen},
    scene::{Id, Role},
    suggest::Found,
    typing::beside,
};

/// The lengths of a style.
struct Look {
    wide: f64,
    tall: f64,
    /// The line of the field, with what is around it.
    head: f64,
    side: f64,
    field: f64,
    /// Under the last line, and on both sides of the lines.
    padding: f64,
    /// The title of a group: above it, under it, and on its left.
    above: f64,
    under: f64,
    indent: f64,
}

const CELLS: Look = Look {
    wide: 660.0,
    tall: 520.0,
    head: 52.0,
    side: 14.0,
    field: 36.0,
    padding: 6.0,
    above: 12.0,
    under: 4.0,
    indent: 10.0,
};
const SMOOTH: Look = Look {
    wide: 820.0,
    tall: 560.0,
    head: 64.0,
    side: 22.0,
    field: 40.0,
    padding: 10.0,
    above: 14.0,
    under: 6.0,
    indent: 12.0,
};
/// Size of the letters of its field, in each style.
pub const LETTERS: f64 = 15.0;
pub const SMOOTH_LETTERS: f64 = 20.0;
/// Between the box and the edge of the window.
const EDGE: f64 = 24.0;
const ABOVE_FIRST: f64 = 10.0;
const SMALL: f64 = 12.0;
/// What is seen around the line that the keyboard chose: the title of its group, and the start of the next line.
const SEEN: (f64, f64) = (40.0, 14.0);

fn look(pen: &Pen<'_>) -> &'static Look {
    if pen.is_smooth() { &SMOOTH } else { &CELLS }
}

/// Draws the palette, and returns the place that it takes, with its shadow.
pub fn draw(pen: &mut Pen<'_>, palette: &Palette) -> Area {
    let colors = pen.colors;
    let cell = pen.edge();
    let sharp = |length: f64| (length / cell).floor() * cell;
    let groups = groups(pen.state, &palette.text, pen.texts);
    let look = look(pen);
    let above = |rank: usize| if rank == 0 { ABOVE_FIRST } else { look.above };
    let title = |rank: usize| above(rank) + LINE + look.under;
    let is_smooth = pen.is_smooth();
    let height = |found: &Found<'_>| match (is_smooth, found.detail.is_empty()) {
        (true, true) => simple::results::ROW,
        (true, false) => simple::results::TALL_ROW,
        (false, _) => ROW,
    };
    let heights = groups.iter().enumerate();
    let content: f64 = heights
        .map(|(rank, group)| title(rank) + group.found.iter().map(height).sum::<f64>())
        .sum();

    let chosen = chosen(pen.state, &groups, palette.current);
    let looked = chosen.filter(|_| pen.width > look_at::LEAST_WINDOW);
    let taken = looked.map_or(0.0, |_| look_at::WIDE);
    let least = looked.map_or(0.0, |(tab, _)| look_at::height(tab));

    // An even number stays on the pixels of a screen at 150 %.
    let top = ((0.16 * pen.height).min(140.0) / 2.0).round() * 2.0;
    let wide = sharp(look.wide.min(pen.width - 2.0 * EDGE));
    let left = sharp((pen.width / 2.0 - look.wide / 2.0).max(EDGE));
    let around = look.head + 3.0 * cell + look.padding;
    let most = look.tall.min(pen.height - top - EDGE);
    let shown = content.max(least).min(most - around).max(ROW);
    let all = Area::new(left, top, wide, shown + around);
    let place = frame(pen, all, Id::PaletteFrame);

    head(
        pen,
        Area::new(
            all.x + cell,
            all.y + cell,
            all.width - 2.0 * cell,
            look.head,
        ),
        palette,
    );
    let line = all.y + cell + look.head;
    pen.fill(
        Area::new(all.x + cell, line, all.width - 2.0 * cell, cell),
        colors.line,
    );

    let list = Area::new(
        all.x + cell + look.padding,
        line + cell,
        all.width - 2.0 * (cell + look.padding) - taken,
        shown,
    );
    let hidden = (content - shown).max(0.0);
    let mut scroll = palette.scroll.clamp(0.0, hidden);
    if palette.is_followed {
        let (mut y, mut index) = (0.0, 0);
        for (rank, group) in groups.iter().enumerate() {
            y += title(rank);
            for found in &group.found {
                let row = height(found);
                if index == palette.current {
                    scroll = scroll.max(y + row + SEEN.1 - shown).min(y - SEEN.0);
                }
                y += row;
                index += 1;
            }
        }
        scroll = scroll.clamp(0.0, hidden);
    }
    pen.scrolls.panel = scroll;

    let former = pen.clip;
    pen.clip = Clip::sharp(pen.units.rect(list));
    let (mut y, mut index) = (list.y - scroll, 0);
    let small = Ink {
        size: SMALL,
        weight: 650,
        ..pen.ink(colors.ink_soft)
    };
    for (rank, group) in groups.iter().enumerate() {
        let room = list.width - 2.0 * look.indent;
        pen.text(
            &group.title,
            Area::new(list.x + look.indent, y + above(rank), room, LINE),
            small,
        );
        y += title(rank);
        for found in &group.found {
            let area = Area::new(list.x, y, list.width, height(found));
            let is_current = index == palette.current;
            row(pen, area, found, &palette.text, index, is_current);
            y += area.height;
            index += 1;
        }
    }
    if let Some((tab, title)) = looked {
        let area = Area::new(all.x, list.y, all.width - cell, shown);
        pen.clip = Clip::sharp(pen.units.rect(area));
        look_at::draw(pen, area, tab, title);
    }
    pen.clip = former;
    let bar = pen.cell();
    let side = Area::new(all.right() - taken - 3.0 * bar, list.y, bar, list.height);
    scroll_mark(pen, side, shown, content, scroll);
    place
}

/// The sign of a terminal that waits, or the one of a search, and the field.
fn head(pen: &mut Pen<'_>, area: Area, palette: &Palette) {
    let cell = pen.cell();
    let look = look(pen);
    let left = area.x + look.side;
    let start = if pen.is_smooth() {
        let place = Area::new(left, area.y, 20.0, area.height);
        pen.icon(&icons::MAGNIFYING_GLASS, place, pen.colors.ink);
        // The letters start a little after the field.
        place.right() + 8.0
    } else {
        let side = 12.0 * cell;
        let sign_width = 7.0 * cell;
        let sign = Ink {
            weight: TITLE,
            size: 11.0 * cell,
            line: 28.0,
            ..pen.ink(pen.colors.lamp)
        };
        let place = left + (side - sign_width) / 2.0;
        pen.text(
            "›",
            Area::new(place, area.y, sign_width + cell, area.height),
            sign,
        );
        left + side + 2.0
    };
    let room = Area::new(start, area.y, area.right() - look.side - start, area.height);
    let field = room.middle(room.width, look.field);
    // The field of the system is under the panel, and seen through it.
    pen.hole(beside(pen.units.rect(field), pen.units));
    let name = pen.texts.get("palette.title");
    let part = pen.part(Id::Palette, field, Role::Field, name);
    part.value.clone_from(&palette.text);
    part.has_keyboard = true;
}
