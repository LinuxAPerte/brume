//! The fields and the large buttons, which are the same in every panel.

use crate::{
    geometry::Area,
    pen::{Ink, Pen, SIZE},
    question::inside,
    scene::{Id, Part, Role},
};

/// Height of a field, and of a button.
pub const CONTROL: f64 = 36.0;
const LEAST_BUTTON: f64 = 96.0;

/// How a field looks.
#[derive(Clone, Copy, Default)]
pub struct Written<'a> {
    pub text: &'a str,
    /// Said in place of an empty text.
    pub hint: &'a str,
    /// The system writes in it.
    pub is_writing: bool,
    pub has_keyboard: bool,
    /// Something is wrong with it.
    pub is_wrong: bool,
    /// Place on the right for a button of the field.
    pub button: f64,
}

/// The system writes in it while it has the keyboard: its field is under the panel, and seen through it.
pub fn field<'a>(
    pen: &'a mut Pen<'_>,
    id: Id,
    area: Area,
    name: String,
    written: Written<'_>,
) -> &'a mut Part {
    let colors = pen.colors;
    let border = if written.is_wrong {
        colors.danger
    } else if written.is_writing {
        colors.lamp
    } else {
        colors.line_strong
    };
    if written.is_writing {
        pen.outline(area.inside(-pen.cell()), border);
    }
    pen.rounded_frame(area, border, colors.surface);
    let own = Area::new(area.x, area.y, area.width - written.button, area.height);
    if written.is_writing {
        pen.hole(inside(pen.units.rect(own), pen.units));
    } else {
        let place = Area::new(own.x + 8.0, own.y, own.width - 16.0, own.height);
        let (text, color) = if written.text.is_empty() {
            (written.hint, colors.ink_soft)
        } else {
            (written.text, colors.ink)
        };
        pen.shortened(text, place, pen.ink(color));
    }
    let part = pen.part(id, own, Role::Field, name);
    written.text.clone_into(&mut part.value);
    part.has_keyboard = written.has_keyboard;
    part
}

/// As wide as its name.
pub fn button_width(pen: &Pen<'_>, name: &str) -> f64 {
    (pen.measure(name, SIZE) + 28.0 + 2.0 * pen.cell()).max(LEAST_BUTTON)
}

pub fn button<'a>(
    pen: &'a mut Pen<'_>,
    id: Id,
    area: Area,
    name: String,
    is_primary: bool,
    has_keyboard: bool,
) -> &'a mut Part {
    let colors = pen.colors;
    let cell = pen.cell();
    let (border, behind, ink, edge) = if is_primary {
        let border = if colors.is_dark {
            colors.lamp_fill
        } else {
            colors.line_strong
        };
        (border, colors.lamp_fill, colors.on_lamp, colors.lamp_edge)
    } else {
        (
            colors.line_strong,
            colors.raised,
            colors.ink,
            colors.key_edge,
        )
    };
    pen.framed(area, border, behind);
    let inside = area.inside(cell);
    if let Some(color) = pen.behind(id, false) {
        pen.touched(inside, color);
    }
    let is_pressed = pen.view.pressed == Some(id) && pen.view.hover == Some(id);
    let low = if is_pressed {
        inside.y
    } else {
        inside.bottom() - cell
    };
    if !pen.is_smooth() {
        pen.fill(Area::new(inside.x, low, inside.width, cell), edge);
    }
    let ink = Ink {
        weight: 600,
        ..pen.ink(ink)
    };
    // Only a key goes down.
    let shift = match (pen.is_smooth(), is_pressed) {
        (true, _) => 0.0,
        (_, true) => 1.0,
        (_, false) => -1.0,
    };
    let text = area.middle(pen.measure(&name, SIZE), area.height);
    let place = Area {
        y: text.y + shift,
        ..text
    };
    pen.text(&name, place, ink);
    if has_keyboard {
        pen.focus(area);
    }
    let part = pen.part(id, area, Role::Button, name);
    part.has_keyboard = has_keyboard;
    part
}

/// The box of a panel, and its shadow. Returns the place of both.
pub fn frame(pen: &mut Pen<'_>, all: Area, id: Id) -> Area {
    let colors = pen.colors;
    let cell = pen.cell();
    let shadow = Area {
        x: all.x + 2.0 * cell,
        y: all.y + 2.0 * cell,
        ..all
    };
    pen.rounded(shadow, colors.shade);
    pen.rounded_frame(all, colors.line_strong, colors.raised);
    pen.part(id, all, Role::None, String::new());
    all.around(shadow)
}

/// Something that is on or off. `whole` also answers the mouse.
pub fn switch<'a>(
    pen: &'a mut Pen<'_>,
    id: Id,
    area: Area,
    whole: Area,
    is_on: bool,
    is_enabled: bool,
) -> &'a mut Part {
    let colors = pen.colors;
    let cell = pen.cell();
    let strength = pen.strength;
    if !is_enabled {
        pen.strength *= 0.45;
    }
    let (border, inside, thumb) = if is_on {
        let border = if colors.is_dark {
            colors.lamp_fill
        } else {
            colors.line_strong
        };
        (border, colors.lamp_fill, colors.on_lamp)
    } else {
        (colors.line_strong, colors.surface, colors.ink_soft)
    };
    pen.framed(area, border, inside);
    let inner = area.inside(cell);
    if let Some(color) = pen.behind(id, false).filter(|_| is_enabled) {
        pen.touched(inner, color);
    }
    let inner = inner.inside(cell);
    let left = if is_on { inner.right() - 16.0 } else { inner.x };
    pen.touched(Area::new(left, inner.y, 16.0, inner.height), thumb);
    pen.strength = strength;
    let part = pen.part(id, whole, Role::Check, String::new());
    part.is_enabled = is_enabled;
    part.is_selected = is_on;
    part
}

/// Shows that the keyboard is on the part that was just drawn.
pub fn follow(pen: &mut Pen<'_>, id: Id, current: Option<Id>, area: Area) {
    if current == Some(id) {
        pen.focus(area);
        if let Some(part) = pen.scene.parts.last_mut() {
            part.has_keyboard = true;
        }
    }
}

/// Says which part of something long is seen: `shown` of its `whole` height, from `scroll`. `side` is the place of the mark.
pub fn scroll_mark(pen: &mut Pen<'_>, side: Area, shown: f64, whole: f64, scroll: f64) {
    let part = |length: f64| length * side.height / whole;
    if whole > shown {
        let mark = Area {
            y: side.y + part(scroll),
            height: part(shown).max(4.0 * side.width),
            ..side
        };
        pen.touched(mark, pen.colors.line_strong);
    }
}
