//! The tabs at the top, over the bar.

use super::{RADIUS, row, toolbar};
use crate::{
    bars::tabs::{active, scroll, widths},
    canvas::Clip,
    geometry::Area,
    pen::Pen,
    scene::{Id, Role},
};

pub const HEIGHT: f64 = 46.0;
const LEFT: f64 = 10.0;
const TAB: f64 = 36.0;
const GAP: f64 = 2.0;
const CONTROLS: f64 = 138.0;

pub fn draw(pen: &mut Pen<'_>, width: f64) {
    let bar = Area::new(0.0, 0.0, width, HEIGHT);
    pen.part(Id::Drag, bar, Role::None, String::new());
    let tabs = &pen.state.tabs;
    let count = tabs.list.len();
    let gaps = GAP * count.saturating_sub(1) as f64;
    // The button for a new tab, a place to take the window, and its buttons.
    let room = (width - 2.0 * LEFT - 40.0 - 32.0 - CONTROLS).max(0.0);
    let (other, in_use) = widths(count, room - gaps);
    let whole = other * count.saturating_sub(1) as f64 + in_use + gaps;
    let shown = whole.min(room);
    let place = active(pen).map(|index| {
        let start = index as f64 * (other + GAP);
        (start, start + in_use)
    });
    let scroll = scroll(pen, whole, shown, place);
    let former = pen.clip;
    let fade = |is_cut: bool| if is_cut { pen.units.pixels(32.0) } else { 0 };
    pen.clip = Clip {
        area: pen.units.rect(Area::new(LEFT, 0.0, shown, HEIGHT)),
        fade_left: fade(scroll > 0.5),
        fade_right: fade(whole - shown - scroll > 0.5),
    };
    let y = (HEIGHT - TAB) / 2.0;
    let mut x = LEFT - scroll;
    for tab in &tabs.list {
        let is_active = tabs.active == Some(tab.id);
        let width = if is_active { in_use } else { other };
        let area = Area::new(x, y, width, TAB);
        let color = row::background(pen, tab, area, RADIUS);
        if is_active {
            let light = Area::new(x + 10.0, area.bottom() - 3.0, width - 20.0, 3.0);
            pen.round(light, 2.0, pen.colors.lamp);
        }
        row::content(pen, tab, area, color);
        x += width + GAP;
    }
    pen.clip = former;
    let button = Area::new(LEFT + shown + 4.0, y, TAB, TAB);
    row::new_tab(pen, button, false);
    toolbar::window_controls(pen, Area::new(width - CONTROLS, 0.0, CONTROLS, 40.0));
}
