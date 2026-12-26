//! Closed tabs kept until the end of their downloads: the engine stops reporting a download, and
//! never saves it if it has just started, when the view that asked for it is closed. Those where
//! something was typed are kept too: a page speaks as it closes, and the engine no longer shows the
//! requests of a closed view.

use super::{
    App,
    sealing::{LOOK_INTERVAL, LOOK_TIMER},
    tab::{Kind, Tab, TabId},
};
use crate::engine::{ViewEvent, dialogs::DialogKind};

/// The page that takes the place of the one that is left.
const EMPTY: &str = "about:blank";

impl App {
    /// Keeps the view of a closed tab if it is still needed. The tab is no longer shown anywhere.
    pub(super) fn park_tab(&mut self, mut tab: Tab) {
        tab.sealing.leave();
        // Nothing leaves a cut bubble, which would refuse the empty page.
        let can_speak = tab.sealing.can_speak() && !tab.is_cut();
        let Some(view) = tab
            .view
            .as_ref()
            .filter(|_| can_speak || self.downloads.need_tab(tab.id))
        else {
            return;
        };
        view.set_visible(false);
        view.set_muted(true);
        // It can be asleep.
        view.resume();
        // Its scripts, its sounds and its camera stop with the page.
        if view.navigate(EMPTY).is_ok() {
            self.downloads.parked.push(tab);
            self.window.set_timer(LOOK_TIMER, LOOK_INTERVAL);
        }
    }

    /// Goes on without the view of this tab. It gets a number of its own, under which it is parked like the
    /// view of a closed tab.
    pub(super) fn part_with_view(&mut self, id: TabId, next: impl FnOnce(&mut Self) + 'static) {
        let new = self.tabs.new_id();
        let tab = self.tabs.get(id).filter(|tab| tab.bubble.is_none());
        if let Some(owner) = tab.and_then(|tab| tab.owner.as_ref()) {
            owner.set(new);
        }
        // What the page has already said comes first.
        self.queue.then(move |app| {
            app.leave_former_view(id);
            next(app);
        });
    }

    fn leave_former_view(&mut self, id: TabId) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        let owner = tab.owner.take().filter(|_| tab.bubble.is_none());
        let Some(new) = owner.map(|owner| owner.get()) else {
            return tab.lose_view();
        };
        let mut former = Tab::new(new, Kind::Page);
        former.view = tab.view.take();
        former.extension_id = tab.extension_id;
        former.url.clone_from(&tab.url);
        former.sealing = tab.sealing.follow_view();
        tab.lose_view();
        self.downloads.follow_view(id, new);
        self.park_tab(former);
        self.ask_frames(new);
    }

    pub(super) fn parked_page_event(&mut self, id: TabId, event: ViewEvent) {
        let mut parked = self.downloads.parked.iter_mut();
        let Some(tab) = parked.find(|tab| tab.id == id) else {
            return;
        };
        match event {
            ViewEvent::NavigationStarted(navigation) if navigation.url == EMPTY => {
                tab.navigation = navigation.id;
            }
            ViewEvent::NavigationCompleted { id, .. } if id == tab.navigation => {
                tab.sealing.replaced();
            }
            // The page wants to be left only after a confirmation, but its tab is already closed. Nobody answers its
            // other questions: one of them sends a payment again.
            ViewEvent::Dialog(dialog) if dialog.kind == DialogKind::Leave => dialog.accept(""),
            // The engine resumes one of its downloads.
            ViewEvent::Download(request) => self.start_download(id, request),
            ViewEvent::FileCheck(check) => self.check_file(check),
            ViewEvent::Outgoing(request) => self.check_outgoing(id, request),
            _ => {}
        }
    }

    /// Closes the views that are no longer needed.
    pub(super) fn release_parked_tabs(&mut self) {
        let parked = std::mem::take(&mut self.downloads.parked);
        self.downloads.parked = parked
            .into_iter()
            .filter(|tab| tab.sealing.can_speak() || self.downloads.need_tab(tab.id))
            .collect();
    }
}
