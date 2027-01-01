//! Places the views in the window. The interface fills it, and the page sits above it in the area
//! the interface leaves free.

use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    App,
    fullscreen::{NOTICE_TIMER, Notices},
    tab::TabId,
};
use crate::{
    engine::view::{Bounds, Corners},
    platform::window::WindowEvent,
    storage::settings::{CellSize, Style},
};

/// Height left free above the page while the interface has not told the place of its bars: the height of one bar and of the
/// line around the page.
const UNKNOWN_BARS: f64 = 50.0;

/// Of the page in the simple style, in logical pixels: `--page-corner` of `ui/css/simple/glass.css`.
const PAGE_CORNER: f64 = 20.0;
/// The same when Brume draws the bars itself, without the line around the page.
const DRAWN_CORNER: f64 = 11.0;
/// How much larger the interface is with large cells. The same number is in `ui/look.js`.
const LARGE: f64 = 1.2;

/// Space used by the interface around the page, in logical pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
pub struct Insets {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// What the interface says of itself above the page.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Above {
    open: bool,
    /// The interface already has the keyboard, and keeps it.
    focused: bool,
    /// Only the mouse opened it: the page keeps the keyboard.
    #[serde(default)]
    is_looked_at: bool,
    /// The last field that it was asked to open.
    turn: u32,
}

#[derive(Default)]
pub struct Layout {
    /// Place of the bars around the page.
    pub insets: Insets,
    /// The same in full screen, where only the search in the page can be there.
    pub full_insets: Insets,
    /// The interface has told the place of its bars since it opened. Before that, nothing says that it draws anything: a page
    /// that filled the window could show a false address bar.
    is_told: bool,
    /// A menu, a panel or the palette is open above the page.
    pub overlay: bool,
    /// What is above the page came with the mouse, and leaves with it.
    is_looked_at: bool,
    /// The user is in a field of the interface.
    pub is_typing: bool,
    /// The tab where the user was in such a field when the window lost the keyboard.
    pub(super) left_typing: Option<TabId>,
    /// What the user asked of the interface before it could listen.
    pub(super) wanted: Option<Value>,
    /// How many times the user asked for a field of the interface.
    turn: u32,
    /// What the user typed while the keyboard was on its way to a field.
    pub(super) letters: String,
    /// The page asked for the whole screen, for a video for example.
    pub page_fullscreen: bool,
    /// The user asked for the whole screen.
    pub user_fullscreen: bool,
    pub notices: Notices,
    pub focused: bool,
    pub is_minimized: bool,
}

impl Layout {
    /// The message that opens a panel.
    pub(super) fn ask(&mut self, panel: &str, data: &Value) -> Value {
        self.turn += u32::from(matches!(panel, "address" | "find" | "palette"));
        json!({ "type": "open", "panel": panel, "data": data, "turn": self.turn })
    }

    fn around_the_page(&self, is_fullscreen: bool) -> Insets {
        let told = if is_fullscreen {
            self.full_insets
        } else {
            self.insets
        };
        if self.is_told {
            return told;
        }
        Insets {
            top: told.top.max(UNKNOWN_BARS),
            ..told
        }
    }
}

impl App {
    pub(super) fn window_event(&mut self, event: WindowEvent) {
        match event {
            WindowEvent::Wake => {}
            WindowEvent::Resized => {
                self.uncover();
                let is_minimized = self.window.is_minimized();
                if !is_minimized {
                    self.place_views();
                }
                if is_minimized != self.layout.is_minimized {
                    self.layout.is_minimized = is_minimized;
                    if let (Some(id), false) = (self.tabs.active_id(), is_minimized) {
                        self.wake_page(id);
                    }
                    self.draw_views();
                }
            }
            WindowEvent::Moved => {
                self.uncover();
                if let Some(native) = &self.native {
                    native.bars.window_moved();
                }
                let views = self.tabs.iter().filter_map(|tab| tab.any_view());
                views
                    .chain(&self.interface)
                    .for_each(|view| view.window_moved());
            }
            WindowEvent::FocusChanged(focused) => {
                if focused != self.layout.focused {
                    self.layout.focused = focused;
                    self.window_changed_focus();
                }
            }
            WindowEvent::CloseRequested => self.request_exit(),
            #[cfg(windows)]
            WindowEvent::CloseSuggested => self.suggest_exit(),
            WindowEvent::Timer(NOTICE_TIMER) => self.end_notice(),
            WindowEvent::Timer(id) => self.timer(id),
            WindowEvent::Incoming => self.open_incoming(),
            WindowEvent::ThemeChanged => self.apply_theme(),
        }
    }

    /// The window comes back to what the user has left. A field of the interface says that it is no longer used once the
    /// window has lost the keyboard: what is typed next would go to the page.
    fn window_changed_focus(&mut self) {
        let active = self.tabs.active_id();
        if !self.layout.focused {
            self.layout.left_typing = active.filter(|_| self.layout.is_typing);
            return;
        }
        self.look_for_the_default_browser();
        let left = self.layout.left_typing.take();
        match &self.interface {
            Some(_) if left.is_some() && left == active && self.draws_as_a_page() => {
                self.layout.is_typing = true;
                // The engine only listens again when the keyboard comes from elsewhere.
                self.window.focus();
                self.focus_interface();
            }
            _ => {
                let native = self.native.as_ref().filter(|_| !self.outbox.ready);
                if !native.is_some_and(|native| native.bars.focus_field()) {
                    self.focus_view();
                }
            }
        }
    }

    /// Space around the page now, in logical pixels.
    pub(super) fn insets(&self) -> Insets {
        self.layout.around_the_page(self.is_fullscreen())
    }

    /// Area of the page, in physical pixels of the window.
    pub(super) fn page_bounds(&self) -> Bounds {
        let (width, height) = self.window.client_size();
        let scale = self.window.scale();
        let physical = |length: f64| (length * scale).round() as i32;
        let insets = self.insets();
        let (x, y) = (physical(insets.left), physical(insets.top));
        Bounds {
            x,
            y,
            width: (width - x - physical(insets.right)).max(0),
            height: (height - y - physical(insets.bottom)).max(0),
            corners: match self.settings.style {
                _ if self.is_fullscreen() => Corners::Whole,
                Style::Simple if self.native.is_some() => Corners::Round(physical(DRAWN_CORNER)),
                Style::Simple => Corners::Round(physical(PAGE_CORNER)),
                // The same lines are in `ui/look.js`.
                Style::Cells => Corners::Notched(physical(match self.settings.cell_size {
                    CellSize::Fine => 1.0,
                    CellSize::Normal => 2.0,
                    CellSize::Large => 3.0,
                })),
            },
        }
    }

    pub(super) fn place_views(&self) {
        if let Some(native) = &self.native {
            native.bars.place(&self.window);
        }
        let (width, height) = self.window.client_size();
        if let Some(interface) = &self.interface {
            interface.set_bounds(Bounds {
                x: 0,
                y: 0,
                width,
                height,
                corners: Corners::Whole,
            });
        }
        if let Some(view) = self.tabs.active().and_then(|tab| tab.view.as_ref()) {
            view.set_bounds(self.page_bounds());
        }
    }

    /// Nothing is drawn while the window is minimized: the animations stop, and the page knows that it is
    /// hidden.
    fn draw_views(&self) {
        let page = self
            .tabs
            .active()
            .filter(|tab| tab.shows_page())
            .and_then(|tab| tab.view.as_ref());
        for view in page.into_iter().chain(&self.interface) {
            view.set_drawn(!self.layout.is_minimized);
        }
    }

    /// Shows the page of the active tab, or uncovers the interface.
    pub(super) fn show_active_page(&mut self) {
        self.follow_veil();
        let active = self.tabs.active();
        let shown = active
            .filter(|tab| tab.shows_page())
            .and_then(|tab| tab.view.as_ref());
        if let Some(view) = shown {
            view.set_bounds(self.page_bounds());
            view.set_visible(true);
        }
        self.order_views();
        // Hidden after the new one is shown, so that nothing flashes in between.
        for tab in self.tabs.iter() {
            let is_shown = active.is_some_and(|active| active.id == tab.id) && shown.is_some();
            if let (Some(view), false) = (&tab.view, is_shown) {
                view.set_visible(false);
            }
        }
        if self.layout.is_minimized {
            self.draw_views();
        }
    }

    /// Puts the page above the interface, unless the interface shows something there. A notice leaves
    /// the mouse to the page.
    pub(super) fn order_views(&self) {
        let page = self
            .tabs
            .active()
            .filter(|tab| tab.shows_page())
            .and_then(|tab| tab.view.as_ref());
        // The bars draw it themselves.
        let is_notice = self.native.is_none()
            && page.is_some()
            && self.layout.notices.is_shown()
            && !self.layout.overlay;
        if let Some(interface) = &self.interface {
            interface.set_reachable(!is_notice);
        }
        let is_pictured = page.is_some()
            && self
                .tabs
                .active()
                .is_some_and(|tab| tab.picture().is_some());
        let above = if self.layout.overlay || is_notice || is_pictured {
            self.interface.as_ref()
        } else {
            page
        };
        if let Some(view) = above {
            view.raise();
        }
        if let Some(view) = self.extensions.window_view() {
            view.raise();
        }
        if let Some(native) = &self.native {
            native.bars.raise_panel();
        }
    }

    /// An interface that has just come was asked for nothing before what waits for it.
    pub(super) fn count_again(&mut self) {
        let has_messages = |native: &super::bars::Native| native.helper.has_messages();
        if self.layout.wanted.is_none() && !self.native.as_ref().is_some_and(has_messages) {
            self.layout.turn = 0;
        }
    }

    /// The news can be older than the last shortcut of the user: "nobody types here" would then let a page that arrives take the
    /// keyboard, and what is typed.
    pub(super) fn hear_overlay(&mut self, above: &Above) {
        let is_old = above.turn != self.layout.turn;
        let is_typing = above.focused || (is_old && self.layout.is_typing);
        if above.is_looked_at && !is_typing {
            let was_looked_at = std::mem::replace(&mut self.layout.is_looked_at, above.open);
            self.layout.is_typing = false;
            if self.layout.overlay != above.open {
                self.layout.overlay = above.open;
                self.uncover();
                self.order_views();
            } else if !was_looked_at {
                // The user has just left a field that was above the page too.
                self.focus_view();
            }
            return;
        }
        if std::mem::take(&mut self.layout.is_looked_at) {
            self.layout.overlay = false;
            if !above.open {
                self.layout.is_typing = is_typing;
                return self.order_views();
            }
        }
        self.set_overlay(above.open, is_typing);
    }

    /// `focused` tells whether the interface already has the keyboard and keeps it.
    pub(super) fn set_overlay(&mut self, open: bool, focused: bool) {
        self.layout.is_typing = focused;
        if self.layout.overlay == open {
            return;
        }
        self.layout.overlay = open;
        if open {
            self.uncover();
            self.order_views();
            // Even when it is `focused`: it can still believe so once the page has received the keyboard.
            self.focus_interface();
        } else {
            self.show_active_page();
            if !focused {
                self.focus_view();
            }
        }
    }

    /// The interface cannot have the keyboard yet. What the user types for it is not for the page, which can
    /// already be there.
    pub(super) fn wait_for_interface(&mut self, message: Value) {
        if message["panel"] != "file-check" {
            self.layout.is_typing = true;
            self.layout.wanted = Some(message);
            self.window.focus();
        }
    }

    /// Gives the keyboard to what the user is looking at.
    pub(super) fn focus_view(&self) {
        if self.layout.wanted.is_some() {
            // What the user types is for the interface, which cannot have the keyboard yet.
            return self.window.focus();
        }
        if let Some(native) = self.native.as_ref().filter(|_| !self.outbox.ready)
            && (native.bars.has_keyboard()
                || native.helper.has_messages()
                || native.bars.is_typing())
        {
            // What is open in the bars keeps it until it is closed. What the user types for a panel that is on its way is
            // not for the site either.
            if !native.bars.focus_field() {
                native.bars.focus();
            }
            return;
        }
        if let Some(view) = self.extensions.window_view() {
            return view.focus();
        }
        // The page of the interface can listen without being on the screen yet.
        let is_shown = self.draws_as_a_page();
        let is_covered = self.layout.overlay && !self.layout.is_looked_at;
        let page = (self.tabs.active()).filter(|tab| tab.shows_page() && !is_covered);
        #[cfg(windows)]
        let page = page.filter(|_| !self.queue.leads_to_a_field());
        match page.and_then(|tab| tab.view.as_ref()) {
            Some(view) => view.focus(),
            None if is_shown && self.interface.is_some() => self.focus_interface(),
            None => match &self.native {
                Some(native) => native.bars.focus(),
                None => self.window.focus(),
            },
        }
    }

    /// The size of the cells also is the one of the page around, as the interface tells again where it goes.
    pub(super) fn size_interface(&self) {
        let is_large =
            self.settings.style == Style::Cells && self.settings.cell_size == CellSize::Large;
        if let Some(view) = &self.interface {
            view.set_zoom(if is_large { LARGE } else { 1.0 });
        }
        self.place_views();
    }

    pub(super) fn set_insets(&mut self, insets: Insets, is_fullscreen: bool) {
        if is_fullscreen {
            self.layout.full_insets = insets;
        } else {
            self.layout.insets = insets;
        }
        self.layout.is_told = true;
        self.place_views();
    }

    /// The interface opens, for the first time or after it stopped.
    pub(super) fn forget_bars(&mut self) {
        self.layout.is_told = false;
        self.place_views();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_never_fills_the_window_before_the_interface_has_answered() {
        let mut layout = Layout::default();
        assert_eq!(layout.around_the_page(false).top, UNKNOWN_BARS);
        assert_eq!(layout.around_the_page(true).top, UNKNOWN_BARS);

        // It stopped: what it said before still counts, but does not give the whole screen.
        layout.insets = Insets {
            left: 240.0,
            top: 90.0,
            ..Insets::default()
        };
        assert_eq!(layout.around_the_page(false), layout.insets);
        assert_eq!(layout.around_the_page(true).top, UNKNOWN_BARS);

        layout.is_told = true;
        assert_eq!(layout.around_the_page(false), layout.insets);
        assert_eq!(layout.around_the_page(true), Insets::default());
    }
}
