//! A window drawn in memory, in a state written as JSON.
#![allow(dead_code, reason = "each test file uses a part of it")]

use brume_native::{Canvas, Id, Interface, Rect, Role, Theme};
use serde_json::Value;

pub struct Screen {
    pub interface: Interface,
    pub size: (i32, i32),
    pub pixels: Vec<u32>,
}

impl Screen {
    /// `size` is in the unit of the style. `changes` completes the state, part by part.
    pub fn new(size: (f64, f64), scale: f64, theme: Theme, changes: Value) -> Self {
        let mut state: Value = serde_json::from_str(include_str!("../states/pages.json")).unwrap();
        merge(&mut state, changes);
        let size = (
            (size.0 * scale).round() as i32,
            (size.1 * scale).round() as i32,
        );
        let mut interface = Interface::new(size, scale, theme, true);
        for (part, value) in state.as_object().unwrap() {
            interface.receive(part, value.clone()).unwrap();
        }
        interface.arrange();
        interface.drawn(true);
        let mut screen = Self {
            interface,
            size,
            pixels: vec![0xffff_ffff; (size.0 * size.1) as usize],
        };
        screen.draw_changes();
        screen
    }

    /// The systems draw it at once.
    pub fn change(&mut self, part: &str, value: Value) {
        self.change_unseen(part, value);
        self.interface.drawn(false);
        self.interface.drawn(true);
    }

    /// The program is late: nothing is drawn yet.
    pub fn change_unseen(&mut self, part: &str, value: Value) {
        self.interface.receive(part, value).unwrap();
        self.interface.arrange();
    }

    /// Draws only what changed, as the systems do, and returns how many pixels it is.
    pub fn draw_changes(&mut self) -> i32 {
        let mut count = 0;
        for area in self.interface.take_changes() {
            let mut part = vec![0; (area.width() * area.height()) as usize];
            for (y, row) in (area.top..).zip(part.chunks_mut(area.width() as usize)) {
                let start = (y * self.size.0 + area.left) as usize;
                row.copy_from_slice(&self.pixels[start..start + row.len()]);
            }
            self.interface.draw(&mut Canvas::new(&mut part, area));
            for (y, row) in (area.top..).zip(part.chunks(area.width() as usize)) {
                let start = (y * self.size.0 + area.left) as usize;
                self.pixels[start..start + row.len()].copy_from_slice(row);
            }
            count += area.width() * area.height();
        }
        self.interface.drawn(false);
        count
    }

    pub fn area(&self, id: Id) -> Rect {
        let part = self.interface.part(id);
        part.unwrap_or_else(|| panic!("{id:?} is not there")).area
    }

    pub fn middle(&self, id: Id) -> (i32, i32) {
        let area = self.area(id);
        ((area.left + area.right) / 2, (area.top + area.bottom) / 2)
    }

    /// The line of the open menu that has this name.
    pub fn line(&self, name: &str) -> Id {
        let mut parts = self.interface.parts();
        let line = parts.find(|part| part.role == Role::Item && part.name == name);
        line.unwrap_or_else(|| panic!("no line {name}")).id
    }

    pub fn move_to(&mut self, id: Id) {
        let (x, y) = self.middle(id);
        self.interface.mouse_moved(x, y);
        self.interface.arrange();
    }

    pub fn click(&mut self, id: Id) -> Vec<Value> {
        // The button that closes a tab appears under the mouse, and moves the one of its sound.
        self.move_to(id);
        let (x, y) = self.middle(id);
        self.interface.mouse_pressed(x, y);
        self.interface.arrange();
        self.interface.mouse_released(x, y);
        self.interface.arrange();
        self.interface.take_requests()
    }
}

pub fn merge(state: &mut Value, changes: Value) {
    match (state, changes) {
        (Value::Object(state), Value::Object(changes)) => {
            for (key, value) in changes {
                merge(state.entry(key).or_insert(Value::Null), value);
            }
        }
        (state, changes) => *state = changes,
    }
}
