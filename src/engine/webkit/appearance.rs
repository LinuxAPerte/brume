//! Place of a view in the window, and what decides whether it is seen.

use gtk::prelude::*;

use super::view::View;
use crate::engine::view::{Bounds, ColorScheme};

impl View {
    pub fn set_bounds(&self, bounds: Bounds) {
        self.host
            .set_bounds(bounds.x, bounds.y, bounds.width, bounds.height);
    }

    pub fn set_visible(&self, visible: bool) {
        self.is_visible.set(visible);
        self.reveal_small();
        self.show();
    }

    /// Without it, the view keeps its place but the engine draws nothing.
    pub fn set_drawn(&self, drawn: bool) {
        self.is_drawn.set(drawn);
        self.show();
    }

    /// The small window of an extension waits for its place without being seen.
    fn reveal_small(&self) {
        if let Some(web) = self.web().filter(|web| web.opacity() < 1.0) {
            web.set_opacity(1.0);
            self.host.set_enabled(true);
        }
    }

    fn show(&self) {
        self.host
            .set_visible(self.is_visible.get() && self.is_drawn.get());
    }

    /// Moves the view above the other ones.
    pub fn raise(&self) {
        self.host.raise();
    }

    /// An unreachable view leaves the mouse to the views below it.
    pub fn set_reachable(&self, reachable: bool) {
        self.host.set_enabled(reachable);
    }

    pub fn focus(&self) {
        if let Some(web) = self.web().filter(|_| !self.has_keyboard()) {
            web.grab_focus();
        }
    }

    /// The keyboard goes from a view to another one at once.
    pub fn refuse_late_keyboard(&self) -> bool {
        false
    }

    /// The view receives what is typed.
    pub fn has_keyboard(&self) -> bool {
        self.web().is_some_and(|web| {
            let focus = web.root().and_then(|window| window.focus());
            // The keyboard may be in a list that the page has opened: the window becomes active again with it.
            focus.is_some_and(|focus| focus == *web || focus.is_ancestor(web))
        })
    }

    /// The menus and the lists follow the window by themselves.
    pub fn window_moved(&self) {}

    /// Applies to every view: GTK has one theme for the whole program.
    pub fn set_color_scheme(&self, scheme: ColorScheme) {
        let is_dark = match scheme {
            // Already set by the window.
            ColorScheme::System => return,
            ColorScheme::Light => false,
            ColorScheme::Dark => true,
        };
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_application_prefer_dark_theme(is_dark);
        }
    }
}
