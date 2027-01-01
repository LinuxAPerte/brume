//! The size of a page.

use super::{App, shortcuts::Action};

/// Zoom levels, in percent.
const ZOOM_LEVELS: &[f64] = &[
    30.0, 50.0, 67.0, 80.0, 90.0, 100.0, 110.0, 125.0, 150.0, 175.0, 200.0, 250.0, 300.0, 400.0,
];

impl App {
    pub(super) fn zoom(&mut self, action: Action) {
        if self.sized_reading(action) {
            return;
        }
        let Some(tab) = self.tabs.active_mut() else {
            return;
        };
        let Some(view) = &tab.view else {
            return;
        };
        let current = (tab.zoom * 100.0).round();
        let level = match action {
            Action::ZoomIn => ZOOM_LEVELS.iter().find(|&&level| level > current),
            Action::ZoomOut => ZOOM_LEVELS.iter().rev().find(|&&level| level < current),
            _ => Some(&100.0),
        };
        if let Some(level) = level {
            view.set_zoom(level / 100.0);
            // The engine only reports the changes made with the mouse wheel.
            tab.zoom = level / 100.0;
        }
    }
}
