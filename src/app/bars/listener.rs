//! What the surfaces and the field of the bars tell them.

use std::rc::Weak;

use brume_native::{Canvas, FieldKey, MenuKey, Part, Rect};
use serde_json::json;

use super::Bars;
use crate::platform::{
    field::Writer,
    surface::{Client, Gesture, Pointer},
};

/// Does not keep the bars alive: they own the surfaces, which own it.
pub struct Listener {
    pub bars: Weak<Bars>,
    /// What is above the page, instead of the bars.
    pub is_panel: bool,
}

impl Client for Listener {
    fn draw(&self, area: Rect, pixels: &mut [u32]) {
        let Some(bars) = self.bars.upgrade() else {
            return;
        };
        let mut interface = bars.interface.borrow_mut();
        if self.is_panel {
            let corner = bars.panel_place.get().unwrap_or_default();
            let area = moved(area, corner.left, corner.top);
            interface.draw_panel(&mut Canvas::new(pixels, area));
            // Its time starts once it is seen, even when a page keeps the computer busy.
            if let Some(id) = interface.notice()
                && bars.notice.replace(Some(id)) != Some(id)
            {
                bars.ask(&json!({ "cmd": "notice-ready", "id": id }));
            }
        } else {
            interface.draw(&mut Canvas::new(pixels, area));
        }
        interface.set_time(bars.elapsed());
        interface.drawn(self.is_panel);
    }

    fn pointer(&self, event: Pointer, gesture: Gesture) {
        let Some(bars) = self.bars.upgrade() else {
            return;
        };
        let corner = bars.panel_place.get().filter(|_| self.is_panel);
        let (left, top) = corner.map_or((0, 0), |corner| (corner.left, corner.top));
        let event = match event {
            Pointer::Moved(x, y) => Pointer::Moved(x + left, y + top),
            Pointer::Pressed(button, x, y) => Pointer::Pressed(button, x + left, y + top),
            Pointer::Released(button, x, y) => Pointer::Released(button, x + left, y + top),
            Pointer::Left | Pointer::Lost | Pointer::Wheel(_) => event,
        };
        bars.follow(event, gesture);
    }

    fn rang(&self) {
        if let Some(bars) = self.bars.upgrade() {
            bars.settle();
        }
    }

    fn key(&self, key: MenuKey, lateness: u32) -> bool {
        let Some(bars) = self.bars.upgrade() else {
            return false;
        };
        let is_used = {
            let mut interface = bars.interface.borrow_mut();
            interface.set_time(bars.elapsed());
            interface.set_gesture(lateness, false);
            interface.key(key)
        };
        if is_used {
            bars.settle();
        }
        is_used
    }

    fn lost_keyboard(&self) {
        if let Some(bars) = self.bars.upgrade()
            && bars.interface.borrow().has_menu()
        {
            bars.interface.borrow_mut().close_menu();
            bars.settle();
        }
    }

    fn parts(&self) -> Vec<Part> {
        let Some(bars) = self.bars.upgrade() else {
            return Vec::new();
        };
        let corner = bars.panel_place.get().filter(|_| self.is_panel);
        let (left, top) = corner.map_or((0, 0), |corner| (corner.left, corner.top));
        let mut parts = bars.interface.borrow().parts_of(self.is_panel);
        for part in &mut parts {
            part.area = moved(part.area, -left, -top);
        }
        parts
    }

    fn used(&self, number: u64) {
        if let Some(bars) = self.bars.upgrade() {
            bars.press_part(|part| part.is_enabled && part.id.number() == number);
        }
    }
}

impl Writer for Listener {
    fn wrote(&self, text: &str) {
        if let Some(bars) = self.bars.upgrade() {
            bars.interface.borrow_mut().typed(text);
            bars.settle();
        }
    }

    fn key(&self, key: FieldKey, text: &str) -> bool {
        self.bars.upgrade().is_some_and(|bars| {
            let is_used = bars.interface.borrow_mut().field_key(key, text);
            bars.settle();
            is_used
        })
    }

    fn left(&self) {
        if let Some(bars) = self.bars.upgrade() {
            bars.interface.borrow_mut().stop_typing();
            bars.settle();
        }
    }
}

pub fn moved(area: Rect, x: i32, y: i32) -> Rect {
    Rect::new(area.left + x, area.top + y, area.right + x, area.bottom + y)
}
