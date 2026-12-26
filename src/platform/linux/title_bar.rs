//! What the mouse does on the title bar, which the interface draws.

use std::{
    cell::Cell,
    time::{Duration, Instant},
};

use gtk::{gdk, prelude::*};

use crate::platform::window::DragArea;

#[derive(Default)]
pub(super) struct TitleBar {
    /// When and where the button was pressed last, to know a double click.
    last: Cell<Option<(Instant, f64, f64)>>,
}

#[derive(PartialEq, Eq)]
pub(super) enum Press {
    Single,
    Double,
}

impl TitleBar {
    /// The system follows the button as long as it is held, to move or resize the window.
    pub fn press(&self, toplevel: &gdk::Toplevel, area: DragArea) -> Press {
        let display = toplevel.display();
        let Some(mouse) = display.default_seat().and_then(|seat| seat.pointer()) else {
            return Press::Single;
        };
        let Some((x, y, held)) = toplevel.device_position(&mouse) else {
            return Press::Single;
        };
        if area == DragArea::Move && self.is_double(&display, x, y) {
            return Press::Double;
        }
        // After a short click, the window would follow the mouse until the next one.
        if !held.contains(gdk::ModifierType::BUTTON1_MASK) {
            return Press::Single;
        }
        let button = gdk::BUTTON_PRIMARY as i32;
        let now = gdk::CURRENT_TIME;
        match area {
            DragArea::Move => toplevel.begin_move(&mouse, button, x, y, now),
            DragArea::ResizeTop => {
                toplevel.begin_resize(gdk::SurfaceEdge::North, Some(&mouse), button, x, y, now);
            }
        }
        Press::Single
    }

    fn is_double(&self, display: &gdk::Display, x: f64, y: f64) -> bool {
        let settings = gtk::Settings::for_display(display);
        let time = Duration::from_millis(settings.gtk_double_click_time().max(0) as u64);
        let distance = f64::from(settings.gtk_double_click_distance());
        let is_double = self.last.get().is_some_and(|(when, left, top)| {
            when.elapsed() <= time && (x - left).abs() <= distance && (y - top).abs() <= distance
        });
        // A third click starts again from the first one.
        self.last.set((!is_double).then(|| (Instant::now(), x, y)));
        is_double
    }
}
