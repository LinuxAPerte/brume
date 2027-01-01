//! Opening, closing and choosing tabs.

use brume_native::Interface;
use serde_json::json;
use url::Url;

use super::{
    App,
    lifecycle::Phase,
    opening::{Pending, Problem},
    outside::is_outside,
    tab::{Kind, Tab, TabId},
};
use crate::{
    engine::{requests::NewWindowRequest, view::View},
    platform::instance,
};

impl App {
    /// Opens an empty tab and gives it the keyboard.
    pub(super) fn new_tab(&mut self) {
        let index = self
            .tabs
            .active_id()
            .and_then(|id| self.tabs.position(id))
            .map(|i| i + 1);
        let id = self.tabs.add(Kind::NewTab, index).id;
        // Its place can be in the middle of a group.
        self.tabs.arrange();
        self.select_tab(id);
        self.focus_address();
    }

    /// Adds a tab next to the one that opens it.
    pub(super) fn add_page(&mut self, opener: Option<TabId>) -> &mut Tab {
        let index = opener.and_then(|id| self.tabs.position_after(id));
        let group = opener.and_then(|id| self.tabs.get(id)?.group);
        let tab = self.tabs.add(Kind::Page, index);
        tab.opener = opener;
        tab.group = group;
        tab
    }

    pub(super) fn open_in_new_tab(&mut self, url: &Url, background: bool) {
        let opener = self.tabs.active_id();
        if background {
            return self.open_behind(opener, self.chosen(url), None);
        }
        let id = self.add_page(opener).id;
        self.open(id, url);
        self.select_tab(id);
    }

    /// Shows the settings, in their tab if it is already open.
    pub(super) fn open_settings(&mut self) {
        let from = self.tabs.active_id();
        let open = self
            .tabs
            .iter()
            .find(|tab| tab.kind == Kind::Settings)
            .map(|tab| tab.id);
        let id = open.unwrap_or_else(|| {
            let index = self
                .tabs
                .active_id()
                .and_then(|id| self.tabs.position(id))
                .map(|i| i + 1);
            let id = self.tabs.add(Kind::Settings, index).id;
            self.tabs.arrange();
            id
        });
        if let Some(tab) = self.tabs.get_mut(id)
            && from != Some(id)
        {
            tab.opener = from;
        }
        self.select_tab(id);
    }

    /// The user goes to this tab, which gets the keyboard.
    pub(super) fn select_tab(&mut self, id: TabId) {
        self.leave_bars();
        self.bring_tab(id);
    }

    /// Only a page has an address to keep. Elsewhere, no field opens, and the keyboard stays where it is.
    pub(super) fn ask_for_bookmark(&mut self) {
        if (self.tabs.active()).is_some_and(|tab| tab.kind == Kind::Page) {
            self.open_panel("bookmark");
        }
    }

    /// The user has finished with the bars. Only a gesture says so, never a page.
    pub(super) fn leave_bars(&mut self) {
        self.layout.is_typing = false;
        self.layout.left_typing = None;
        self.layout.wanted = None;
        if self.outbox.ready {
            self.send(&json!({ "type": "leave" }));
        }
        if let Some(native) = &self.native {
            native.bars.change(Interface::leave_all);
        }
    }

    /// Shows a tab that the user may not have chosen: a page can open one, or close its own. The keyboard stays where
    /// something is typed, or another page would read the rest.
    pub(super) fn bring_tab(&mut self, id: TabId) {
        self.leave_page();
        self.tabs.select(id);
        self.wake_page(id);
        self.wake_tab(id);
        self.wait_for_drawing();
        self.show_active_page();
        // The window can also be away.
        let left = self.layout.left_typing.take();
        self.layout.left_typing = left.map(|_| id);
        if !self.layout.is_typing {
            self.focus_view();
        }
    }

    /// Ends what only makes sense for the page being left.
    fn leave_page(&mut self) {
        self.menu = None;
        if let Some(finder) = self
            .tabs
            .active()
            .and_then(|tab| tab.view.as_ref())
            .and_then(View::finder)
        {
            let _ = finder.stop();
        }
        if self.layout.page_fullscreen {
            self.layout.page_fullscreen = false;
            self.apply_fullscreen();
        }
    }

    pub(super) fn close_tab(&mut self, id: TabId) {
        let is_active = self.tabs.active_id() == Some(id);
        if is_active {
            self.leave_page();
        }
        self.questions.forget_tab(id);
        let Some(tab) = self.tabs.close(id) else {
            return;
        };
        self.park_tab(tab);
        self.policy.forget(id);
        self.forget_closed_icons();
        self.icons.forget_picture(id);
        match self.tabs.active_id() {
            Some(_) if !is_active => {}
            Some(next) => self.bring_tab(next),
            None => self.new_tab(),
        }
    }

    pub(super) fn close_other_tabs(&mut self, id: TabId) {
        let others: Vec<_> = self
            .tabs
            .iter()
            .map(|tab| tab.id)
            .filter(|&other| other != id)
            .collect();
        self.select_tab(id);
        for other in others {
            self.ask_to_close(other);
        }
    }

    pub(super) fn duplicate_tab(&mut self, id: TabId) {
        let Some(tab) = self.tabs.get(id).filter(|tab| tab.kind == Kind::Page) else {
            return;
        };
        let index = self.tabs.position(id).map(|index| index + 1);
        let Ok(url) = Url::parse(tab.shown_url()) else {
            return;
        };
        let group = tab.group;
        let tab = self.tabs.add(Kind::Page, index);
        tab.group = group;
        let copy = tab.id;
        self.tabs.arrange();
        self.open(copy, &url);
        self.select_tab(copy);
    }

    /// Opens the window asked by a page as a tab.
    pub(super) fn open_window(
        &mut self,
        opener: TabId,
        request: NewWindowRequest,
        background: bool,
    ) {
        if Url::parse(&request.url).is_ok_and(|url| is_outside(&url)) {
            return self.ask_from_page(opener, request.url.clone(), request.user_initiated);
        }
        let tab = self.add_page(Some(opener));
        tab.url.clone_from(&request.url);
        tab.loading = true;
        tab.has_opener = true;
        tab.pending = Some(Pending::Attach(request));
        let id = tab.id;
        self.wake_tab(id);
        if !background {
            self.bring_tab(id);
        }
    }

    pub(super) fn view_failed(&mut self, id: TabId) {
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.lose_early_view();
            if tab.kind != Kind::Page {
                // It was only made in advance.
                return;
            }
            tab.pending = None;
            tab.loading = false;
            tab.view = None;
            tab.sealing.restart();
            tab.problem = Some(Problem::Crashed);
        }
    }

    /// Creates the views that were waiting, starting with the visible one.
    pub(super) fn wake_waiting_tabs(&mut self) {
        let active = self.tabs.active_id();
        if let Some(id) = active {
            self.wake_tab(id);
        }
        let attached: Vec<_> = self
            .tabs
            .iter()
            .filter(|tab| tab.loading && Some(tab.id) != active)
            .map(|tab| tab.id)
            .collect();
        for id in attached {
            self.wake_tab(id);
        }
    }

    /// Opens the addresses sent by another start of the browser.
    pub(super) fn open_incoming(&mut self) {
        if self.engine.phase == Phase::Leaving {
            // The next start opens them.
            return;
        }
        for address in instance::take_incoming() {
            if address.is_empty() {
                self.new_tab();
            } else if let Some(url) =
                super::address::resolve(&address, self.settings.search_address())
            {
                self.open_in_new_tab(&url, false);
            }
        }
        self.window.activate();
    }

    /// Answers the notice of a window that was blocked. The page can ask for another one just before the click.
    pub(super) fn open_blocked_window(&mut self, open: bool, address: Option<&str>) {
        let is_named = |url: &mut String| address.is_none_or(|named| named == url);
        let tab = self.tabs.active_mut();
        let blocked = tab.and_then(|tab| tab.blocked_window.take_if(is_named));
        // The engine never lets a page open a file, and it would not see that a page asked for this one.
        if let Some(url) = blocked
            .filter(|_| open)
            .and_then(|url| Url::parse(&url).ok())
            .filter(|url| matches!(url.scheme(), "http" | "https"))
        {
            self.open_in_new_tab(&url, false);
        }
    }
}
