//! The open menu, above everything else.

use crate::{
    art::icons,
    canvas::Clip,
    geometry::Area,
    menu::{Item, Line, Menu},
    pen::{Pen, SIZE},
    scene::{Id, Role},
};

/// The lengths of a style.
struct Look {
    row: f64,
    padding: f64,
    /// Between the icon, the name and the keys.
    space: f64,
    /// Space on the left of the icons and on the right of the keys.
    left: f64,
    right: f64,
    /// Size of the letters of the keys.
    keys: f64,
    /// Around a rule: above and under it, and on both sides.
    rule: (f64, f64),
    /// The narrowest menu, and the narrowest one of the window.
    least: (f64, f64),
}

const CELLS: Look = Look {
    row: 32.0,
    padding: 4.0,
    space: 10.0,
    left: 6.0,
    right: 10.0,
    keys: SIZE,
    rule: (4.0, 6.0),
    least: (248.0, 304.0),
};
const SMOOTH: Look = Look {
    row: 36.0,
    padding: 6.0,
    space: 12.0,
    left: 11.0,
    right: 11.0,
    keys: 12.0,
    rule: (5.0, 8.0),
    least: (296.0, 304.0),
};
const WIDEST: f64 = 372.0;
/// Between the menu and the edge of the window.
const EDGE: f64 = 8.0;

const LEVEL: f64 = 60.0;

fn look(pen: &Pen<'_>) -> &'static Look {
    if pen.is_smooth() { &SMOOTH } else { &CELLS }
}

fn height_of(pen: &Pen<'_>, line: &Line) -> f64 {
    let look = look(pen);
    match line {
        Line::Rule => 2.0 * look.rule.0 + pen.edge(),
        Line::Zoom { .. } | Line::Item(_) => look.row,
    }
}

/// Draws the menu, and returns the place that it takes, with its shadow.
pub fn draw(pen: &mut Pen<'_>, menu: &Menu, lines: &[Line]) -> Area {
    let colors = pen.colors;
    let cell = pen.cell();
    let look = look(pen);
    let edge = look.padding + pen.edge();
    let content = lines.iter().map(|line| match line {
        Line::Item(item) => {
            let keys = if item.keys.is_empty() {
                0.0
            } else {
                look.space + pen.measure(&item.keys, look.keys)
            };
            look.left
                + pen.icon_side()
                + look.space
                + pen.measure(&item.label, SIZE)
                + keys
                + look.right
        }
        Line::Rule | Line::Zoom { .. } => 0.0,
    });
    let least = if menu.is_end {
        look.least.1
    } else {
        look.least.0
    };
    let wide = content.fold(0.0, f64::max) + 2.0 * edge;
    // Whole cells, so that the frame is sharp.
    let wide = (wide / cell).ceil() * cell;
    let wide = wide.clamp(least, WIDEST).min(pen.width - 2.0 * EDGE);
    let whole: f64 = lines.iter().map(|line| height_of(pen, line)).sum();
    let height = (whole + 2.0 * edge).min(pen.height - 2.0 * EDGE);
    let left = if menu.is_end { menu.x - wide } else { menu.x };
    let left = left.min(pen.width - wide - EDGE).max(EDGE);
    // Near the bottom, it goes up from the mouse.
    let top = if menu.y > 0.6 * pen.height {
        menu.y - height
    } else {
        menu.y
    };
    let top = top.min(pen.height - height - EDGE).max(EDGE.min(menu.y));
    let sharp = |length: f64| (length / cell).floor() * cell;
    let all = Area::new(sharp(left), sharp(top), wide, height);
    let shadow = Area::new(all.x + 2.0 * cell, all.y + 2.0 * cell, wide, height);
    pen.rounded(shadow, colors.shade);
    pen.rounded_frame(all, colors.line_strong, colors.raised);
    // A click between two lines is still in the menu.
    pen.part(Id::MenuFrame, all, Role::None, String::new());

    let list = Area::new(
        all.x + edge,
        all.y + edge,
        wide - 2.0 * edge,
        height - 2.0 * edge,
    );
    // In a small window, the current line stays in sight.
    let shown = menu.current.map_or(0, |current| current + 1);
    let above: f64 = lines[..shown.min(lines.len())]
        .iter()
        .map(|line| height_of(pen, line))
        .sum();
    let mut y = list.y - (above - list.height).max(0.0);
    let former = pen.clip;
    pen.clip = Clip::sharp(pen.units.rect(list));
    for (index, line) in lines.iter().enumerate() {
        let area = Area::new(list.x, y, list.width, height_of(pen, line));
        match line {
            Line::Rule => {
                let rule = Area::new(
                    area.x + look.rule.1,
                    area.y + look.rule.0,
                    area.width - 2.0 * look.rule.1,
                    pen.edge(),
                );
                pen.fill(rule, colors.line);
            }
            &Line::Zoom {
                percent,
                is_disabled,
            } => zoom(pen, area, percent, is_disabled),
            Line::Item(item) => row(pen, area, item, index, menu.current == Some(index)),
        }
        y += area.height;
    }
    pen.clip = former;
    Area::new(all.x, all.y, wide + 2.0 * cell, height + 2.0 * cell)
}

fn row(pen: &mut Pen<'_>, area: Area, item: &Item, index: usize, is_current: bool) {
    let (colors, look) = (pen.colors, look(pen));
    let id = Id::MenuLine(index);
    let is_current = is_current && !item.is_disabled;
    if is_current {
        let is_pressed = pen.view.pressed == Some(id);
        pen.touched(
            area,
            match (is_pressed, pen.is_smooth()) {
                (true, _) => colors.press,
                (_, true) => colors.hover,
                (_, false) => colors.lamp_soft,
            },
        );
    }
    let strength = pen.strength;
    if item.is_disabled {
        pen.strength *= 0.45;
    }
    let side = pen.icon_side();
    let color = if is_current {
        colors.ink
    } else {
        colors.ink_soft
    };
    pen.icon(
        item.icon,
        Area::new(area.x + look.left, area.y, side, area.height),
        color,
    );
    let left = area.x + look.left + side + look.space;
    let mut right = area.right() - look.right;
    if !item.keys.is_empty() {
        let size = pen.measure(&item.keys, look.keys);
        right -= size;
        let place = Area::new(right, area.y, size, area.height);
        let ink = pen.ink(colors.ink_soft);
        let ink = ink.sized(look.keys);
        pen.text(&item.keys, place, ink);
        right -= look.space;
    }
    let place = Area::new(left, area.y, right - left, area.height);
    pen.shortened(&item.label, place, pen.ink(colors.ink));
    pen.strength = strength;
    let part = pen.part(id, area, Role::Item, item.label.clone());
    part.is_enabled = !item.is_disabled;
    part.is_selected = is_current;
    part.value.clone_from(&item.keys);
}

fn zoom(pen: &mut Pen<'_>, area: Area, percent: u64, is_disabled: bool) {
    let (colors, look) = (pen.colors, look(pen));
    let strength = pen.strength;
    let side = pen.icon_side();
    let sign = Area::new(area.x + look.left, area.y, side, area.height);
    pen.icon(&icons::MAGNIFYING_GLASS_PLUS, sign, colors.ink_soft);
    let name = Area::new(sign.right() + look.space, area.y, 100.0, area.height);
    pen.text(&pen.texts.get("zoom.title"), name, pen.ink(colors.ink));
    if is_disabled {
        pen.strength *= 0.45;
    }
    let mut right = area.right() - 2.0;
    for (id, text, wide) in [
        (Id::ZoomIn, "zoom.in", look.row),
        (Id::ZoomReset, "zoom.reset", LEVEL),
        (Id::ZoomOut, "zoom.out", look.row),
    ] {
        let place = Area::new(right - wide, area.y, wide, look.row);
        right -= wide + 2.0;
        let behind = pen.behind(id, false).filter(|_| !is_disabled);
        if let Some(color) = behind {
            pen.touched(place, color);
        }
        match id {
            Id::ZoomIn => pen.icon(&icons::PLUS, place, colors.ink_soft),
            Id::ZoomOut => pen.icon(&icons::MINUS, place, colors.ink_soft),
            _ => {
                let level = pen.texts.percent(percent);
                let size = pen.measure(&level, SIZE);
                pen.text(&level, place.middle(size, look.row), pen.ink(colors.ink));
            }
        }
        let name = pen.texts.get(text);
        pen.part(id, place, Role::Button, name).is_enabled = !is_disabled;
    }
    pen.strength = strength;
}
