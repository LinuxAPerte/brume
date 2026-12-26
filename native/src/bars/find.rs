//! The bar of the search in the page.

use super::{Look, icon_button};
use crate::{
    art::icons,
    find::Find,
    geometry::Area,
    pen::{LINE, Pen, SIZE},
    scene::{Id, Role},
};

const HEIGHT: f64 = 48.0;
const LEFT: f64 = 12.0;
const RIGHT: f64 = 6.0;
const SPACE: f64 = 8.0;
const FIELD: (f64, f64) = (280.0, 36.0);
const PADDING: f64 = 10.0;
const RESULT: f64 = 104.0;
const BUTTON: (f64, f64) = (36.0, 32.0);
const BOX: f64 = 20.0;
/// Between a box and its name.
const GAP: f64 = 10.0;

/// Where the search is in the page, and whether there is something to go to.
fn result(pen: &Pen<'_>, term: &str) -> (String, Option<bool>) {
    let found = pen.state.page.as_ref().and_then(|page| page.found);
    match found.filter(|_| !term.is_empty()) {
        None => (String::new(), None),
        Some((_, 0)) => (pen.texts.get("find.none"), Some(false)),
        Some((current, count)) => {
            let text = pen.texts.get("find.position");
            let text = text.replace("{current}", &current.max(1).to_string());
            (text.replace("{count}", &count.to_string()), Some(true))
        }
    }
}

/// Draws the bar at the top of `place`, and returns the height that it takes.
pub fn draw(pen: &mut Pen<'_>, place: Area, find: &Find) -> f64 {
    let colors = pen.colors;
    let cell = pen.cell();
    let area = Area::new(place.x, place.y, place.width, HEIGHT);
    pen.fill(area, colors.mist);
    pen.fill(
        Area::new(place.x, area.bottom(), place.width, cell),
        colors.line,
    );
    let centered =
        |x: f64, (wide, high): (f64, f64)| Area::new(x, area.y + (HEIGHT - high) / 2.0, wide, high);
    let (text, found) = result(pen, &find.term);
    let is_found = found == Some(true);

    let case = pen.texts.get("find.match-case");
    let case_width = BOX + GAP + pen.measure(&case, SIZE);
    let result_width = RESULT.max(pen.measure(&text, SIZE));
    let others = LEFT + result_width + 3.0 * BUTTON.0 + case_width + 5.0 * SPACE + RIGHT;
    // In a small window, the field gives its place first, then the name of the box.
    let has_name = place.width - others >= 80.0;
    let others = if has_name {
        others
    } else {
        others - GAP - pen.measure(&case, SIZE)
    };
    let field = centered(
        area.x + LEFT,
        (FIELD.0.min(place.width - others).max(40.0), FIELD.1),
    );
    draw_field(pen, field, find, found == Some(false));

    let mut x = field.right() + SPACE;
    let line = centered(x, (result_width, LINE));
    pen.text(&text, line, pen.ink(colors.ink_soft));
    if !text.is_empty() {
        pen.part(Id::FindResult, line, Role::Status, text);
    }
    x = line.right() + SPACE;
    for (id, icon, name) in [
        (Id::FindPrevious, &icons::CARET_UP, "find.previous"),
        (Id::FindNext, &icons::CARET_DOWN, "find.next"),
    ] {
        let look = Look {
            is_disabled: !is_found,
            ..Look::default()
        };
        let name = pen.texts.get(name);
        icon_button(pen, id, centered(x, BUTTON), icon, name, look);
        x += BUTTON.0 + SPACE;
    }

    let square = centered(x, (BOX, BOX));
    let (border, inside) = match (find.match_case, colors.is_dark) {
        (true, true) => (colors.lamp_fill, colors.lamp_fill),
        (true, false) => (colors.line_strong, colors.lamp_fill),
        _ => (colors.line_strong, colors.surface),
    };
    pen.framed(square, border, inside);
    if find.match_case {
        pen.icon(&icons::CHECK, square, colors.on_lamp);
    }
    if has_name {
        let name = Area::new(square.right() + GAP, line.y, pen.measure(&case, SIZE), LINE);
        pen.text(&case, name, pen.ink(colors.ink));
    }
    let whole = Area::new(x, square.y, if has_name { case_width } else { BOX }, BOX);
    pen.part(Id::FindCase, whole, Role::Check, case).is_selected = find.match_case;

    let close = centered(area.right() - RIGHT - BUTTON.0, BUTTON);
    let name = pen.texts.get("find.close");
    icon_button(pen, Id::CloseFind, close, &icons::X, name, Look::default());
    HEIGHT + cell
}

fn draw_field(pen: &mut Pen<'_>, area: Area, find: &Find, is_missing: bool) {
    let colors = pen.colors;
    let border = if find.is_writing {
        pen.outline(area.inside(-pen.cell()), colors.lamp);
        colors.lamp
    } else if is_missing {
        colors.danger
    } else if pen.view.hover == Some(Id::Find) {
        colors.ink_soft
    } else {
        colors.line_strong
    };
    pen.rounded_frame(area, border, colors.surface);
    let name = pen.texts.get("find.title");
    // The system draws the text while the user writes.
    if !find.is_writing {
        let place = area.inside(PADDING);
        let place = Area::new(place.x, area.y, place.width, area.height);
        let (text, color) = if find.term.is_empty() {
            (name.as_str(), colors.ink_soft)
        } else {
            (find.term.as_str(), colors.ink)
        };
        pen.shortened(text, place, pen.ink(color));
    }
    pen.part(Id::Find, area, Role::Field, name)
        .value
        .clone_from(&find.term);
}
