//! What proposes to make groups, when many tabs are in none.

use super::{Look, button, key};
use crate::{
    art::icons::symbols,
    column::Column,
    geometry::Area,
    pen::Pen,
    scene::{Id, Role},
};

const PADDING: f64 = 12.0;
const LINE: f64 = 20.0;
const BUTTON: f64 = 34.0;

/// Draws it at the bottom of `room`, if there is something to propose. Returns where it starts.
pub fn draw(pen: &mut Pen<'_>, room: Area) -> f64 {
    let Some(possible) = pen.state.tabs.possible else {
        return room.bottom();
    };
    let text = pen.texts.count("possible.offer", possible.groups);
    let text = pen.texts.with_number(&text, "{tabs}", possible.tabs);
    let ink = pen.plain(pen.colors.ink).sized(12.5);
    let width = room.width - PADDING - 8.0 - BUTTON - 8.0;
    let lines = pen.wrapped(&text, width, ink);
    let letters = lines.len() as f64 * LINE;
    let first = letters.max(BUTTON);
    let height = 10.0 + first + 8.0 + BUTTON + 10.0;
    let card = Area::new(room.x, room.bottom() - height - 8.0, room.width, height);
    pen.round(card, 10.0, pen.colors.field);
    pen.part(Id::Column(Column::Offer), card, Role::Status, text);
    let mut y = card.y + 10.0 + (first - letters) / 2.0;
    for line in &lines {
        let place = Area::new(card.x + PADDING, y, width, LINE);
        pen.text(line, place, ink);
        y += LINE;
    }
    let leave = Area::new(
        card.right() - 8.0 - BUTTON,
        card.y + 10.0 + (first - BUTTON) / 2.0,
        BUTTON,
        BUTTON,
    );
    let look = Look::new(pen.colors.ink);
    let name = pen.texts.get("close");
    button(
        pen,
        Id::Column(Column::Leave),
        leave,
        &symbols::X,
        name,
        look,
    );
    let name = pen.texts.get("possible.make");
    let place = (card.x + PADDING, card.bottom() - 10.0 - BUTTON);
    key(pen, Id::Column(Column::Tidy), place, &name);
    card.y - 8.0
}
