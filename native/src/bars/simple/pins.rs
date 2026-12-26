//! The pinned sites, over the tabs.

use super::{
    column::{TAB, under},
    icons,
};
use crate::{
    art::icons::symbols,
    column::Column,
    geometry::Area,
    pen::Pen,
    scene::{Id, Role},
};

const COLUMNS: usize = 5;

/// Returns where the next part starts.
pub fn draw(pen: &mut Pen<'_>, inside: Area, y: f64, is_narrow: bool) -> f64 {
    let tabs = &pen.state.tabs;
    if tabs.pins.is_empty() {
        return y;
    }
    let (count, gap, height) = if is_narrow {
        (1, 4.0, TAB)
    } else {
        (COLUMNS, 6.0, 44.0)
    };
    let width = (inside.width - gap * (count - 1) as f64) / count as f64;
    for (place, pin) in tabs.pins.iter().enumerate() {
        let (column, row) = ((place % count) as f64, (place / count) as f64);
        let (x, y) = (inside.x + column * (width + gap), y + row * (height + gap));
        let area = Area::new(x, y, width, height);
        let tab = tabs.of_pin(pin.id);
        let is_active = tab.is_some_and(|tab| tabs.active == Some(tab.id));
        let is_over = pen.view.hover == Some(Id::Column(Column::Pin(pin.id)));
        if is_active {
            pen.lifted(area, 10.0);
        } else if is_over {
            pen.round(area, 10.0, pen.colors.press);
        } else if !is_narrow {
            pen.round(area, 10.0, pen.colors.field);
        }
        match tab.filter(|tab| tab.icon.is_some()) {
            _ if pin.veiled => {
                pen.symbol(&symbols::EYE_SLASH, area, icons::PIN.symbol, pen.colors.ink)
            }
            Some(tab) => icons::tab(pen, tab, area, icons::PIN, pen.colors.ink),
            None => icons::kept(pen, pin.icon.as_deref(), &pin.title, area, icons::PIN),
        }
        let has_news = tab.is_some_and(|tab| tab.news);
        if has_news && !is_active {
            let dot = Area::new(area.right() - 15.0, area.y + 6.0, 8.0, 8.0);
            pen.round(dot.inside(-2.0), 6.0, pen.colors.mist);
            pen.round(dot, 4.0, pen.colors.lamp_fill);
        }
        let title = if pin.veiled {
            pen.texts.get("tab.veiled").to_string()
        } else {
            pin.title.clone()
        };
        let name = if has_news {
            format!("{title}, {}", pen.texts.get("pin.news"))
        } else {
            title
        };
        let part = pen.part(Id::Column(Column::Pin(pin.id)), area, Role::Button, name);
        part.is_selected = is_active;
    }
    let rows = tabs.pins.len().div_ceil(count) as f64;
    let end = y + rows * (height + gap) - gap;
    if is_narrow {
        under(pen, inside, end)
    } else {
        end + 12.0
    }
}
