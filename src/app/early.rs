//! The view of a tab: when it is created, and when it opens its address. Creating one takes the engine about a
//! tenth of a second. This starts before the address is known, as soon as the user begins to type it, or
//! before it may be opened: the first request of a page waits for the blocker, but its view does not.

use std::{cell::Cell, rc::Rc, time::Instant};

#[cfg(windows)]
use super::demo;
use super::{
    App,
    opening::Pending,
    policy::{Client, Source},
    tab::{Kind, Tab, TabId},
};
#[cfg(windows)]
use crate::engine::content::Answers;
use crate::{
    engine::view::{Role, View},
    platform,
    timeline::mark,
};

pub(super) const EARLY_TIMER: usize = 13;
/// Time left to the user to open something once they stop typing.
const EARLY: u32 = 10_000;
pub(super) const LATE_TIMER: usize = 16;
/// A usual start takes ten times less.
pub(super) const LATE: u32 = 5_000;

/// The view that a tab has before it opens anything.
#[derive(Default)]
pub struct Early {
    /// Number of the last view asked for. One that comes back with another number is of no use.
    turn: u32,
    is_asked: bool,
    view: Option<View>,
}

impl Early {
    pub fn view(&self) -> Option<&View> {
        self.view.as_ref()
    }

    /// Closes the view, or refuses it if it is still on its way.
    pub fn forget(&mut self) {
        self.turn += 1;
        self.is_asked = false;
        self.view = None;
    }

    pub fn is_needed(&self) -> bool {
        !self.is_asked && self.view.is_none()
    }

    fn ask(&mut self) -> u32 {
        self.turn += 1;
        self.is_asked = true;
        self.turn
    }

    /// Tells whether this is the view that the tab waits for.
    fn is_awaited(&self, turn: u32) -> bool {
        self.is_asked && self.turn == turn
    }

    fn keep(&mut self, view: View) {
        self.is_asked = false;
        self.view = Some(view);
    }
}

impl App {
    /// Opens a tab that has something to show and does not have a view yet.
    pub(super) fn wake_tab(&mut self, id: TabId) {
        if !self.engine.is_ready() {
            return;
        }
        let is_active = self.tabs.active_id() == Some(id);
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        if tab.kind != Kind::Page || tab.pending.is_none() {
            return;
        }
        if !self.blocker.is_ready() {
            // The first requests of a page must already be filtered. Its view can be made meanwhile.
            if is_active && tab.view.is_none() {
                self.ask_view(id);
                self.window.set_timer(LATE_TIMER, LATE);
            }
            return;
        }
        if tab.view.is_some() {
            tab.pending = None;
            if let Some(target) = tab.target.take() {
                self.load(id, target);
            }
            return;
        }
        if tab.is_waiting() {
            // This icon was a guess: the address can lead to another site.
            tab.icon = self.icons.set(id, Vec::new());
        }
        match tab.early.view.take() {
            Some(view) => self.open_in(id, view),
            None => self.ask_view(id),
        }
    }

    /// Tells why the page does not come, for as long as it waits for the blocker.
    pub(super) fn explain_wait(&self) {
        let waits = |tab: &Tab| tab.pending.is_some();
        if self.blocker.is_ready() || !self.tabs.active().is_some_and(waits) {
            return self.window.stop_timer(LATE_TIMER);
        }
        self.toast("blocker-late");
    }

    /// The user types what the first screen of a tab is going to open.
    pub(super) fn expect_page(&mut self) {
        // An engine that has just stopped is left in peace, and the blocker comes first.
        let is_calm = !self.engine.crashes.is_recent(Instant::now());
        if !is_calm || !self.engine.is_ready() || !self.blocker.is_ready() {
            return;
        }
        let tab = self.tabs.active().filter(|tab| tab.kind == Kind::NewTab);
        if let Some(id) = tab.map(|tab| tab.id) {
            self.ask_view(id);
            self.window.set_timer(EARLY_TIMER, EARLY);
        }
    }

    /// Nothing was opened: these views would only take memory.
    pub(super) fn forget_early_views(&mut self) {
        self.window.stop_timer(EARLY_TIMER);
        let unused = |tab: &&mut Tab| tab.view.is_none() && tab.pending.is_none();
        for tab in self.tabs.iter_mut().filter(unused) {
            tab.lose_early_view();
        }
    }

    /// Creates the view of a tab, unless it is already on its way.
    fn ask_view(&mut self, id: TabId) {
        if !self.tabs.get(id).is_some_and(|tab| tab.early.is_needed()) {
            return;
        }
        if self.renew_bubble(id).is_err() {
            return self.view_failed(id);
        }
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        let queue = self.queue.clone();
        let owner = Rc::new(Cell::new(id));
        let client = Rc::new(Client {
            source: Source::Page(owner.clone()),
            policy: self.policy.clone(),
            queue: self.queue.clone(),
            wire: tab.bubble.as_ref().map(|bubble| bubble.wire.clone()),
        });
        tab.owner = Some(owner);
        // A bubble has an engine of its own.
        let is_of_bubble = tab.bubble.is_some();
        let turn = tab.early.ask();
        let creation = self.engine.begin_creation();
        mark("the view of a page is asked for");
        let environment = tab
            .bubble
            .as_ref()
            .map(|bubble| bubble.environment.clone())
            .or_else(|| self.engine.environment().cloned());
        let started = self.window.create_view_host(false).and_then(|host| {
            View::create(
                &environment.ok_or(platform::Error::empty())?,
                host,
                Role::Page {
                    is_proxied: self.settings.mullvad,
                    #[cfg(windows)]
                    answers: self.options.is_demo.then(|| {
                        let is_french = self.speaks_french();
                        Answers {
                            policy: demo::POLICY,
                            source: Box::new(move |url| Some(demo::content(url, is_french))),
                        }
                    }),
                },
                self.options.scale,
                client,
                move |view| {
                    queue.then(move |app| {
                        app.creation_ended(creation, &view);
                        if !is_of_bubble {
                            app.engine_answered(&view);
                        }
                        app.view_created(id, turn, view);
                    });
                },
            )
        });
        if started.is_err() {
            return self.view_failed(id);
        }
        if !is_of_bubble {
            self.await_first_view();
        }
    }

    fn view_created(&mut self, id: TabId, turn: u32, view: platform::Result<View>) {
        mark("the view of a page is created");
        if !self.engine.is_ready() {
            // The view is dropped, so that the engine can stop. The next engine opens the address.
            return;
        }
        // The tab may have been closed meanwhile, or the engine started again: the view is then dropped.
        let is_awaited = |tab: &Tab| tab.early.is_awaited(turn);
        if !self.tabs.get(id).is_some_and(is_awaited) {
            return;
        }
        let Ok(view) = view else {
            return self.view_failed(id);
        };
        self.tabs.view_count += 1;
        let order = self.tabs.view_count;
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.view_order = order;
            tab.early.keep(view);
        }
        self.wake_tab(id);
    }

    /// Opens in a new view what its tab waits for.
    fn open_in(&mut self, id: TabId, view: View) {
        self.apply_download_folder(&view);
        let bounds = self.page_bounds();
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        // A page that loads behind has the size that it will be seen at.
        view.set_bounds(bounds);
        // A view that was closed to save memory comes back as the user had set it.
        view.set_muted(tab.muted);
        view.set_zoom(tab.zoom);
        let opened = match tab.pending.take() {
            // The address may have changed while the view was being created.
            Some(Pending::Open) | None => {
                let place = tab.sleep.place.as_ref();
                let storage = place
                    .filter(|place| place.url == tab.shown_url())
                    .and_then(|place| place.storage.as_deref());
                match storage {
                    Some(storage) => view.open_again(tab.shown_url(), storage),
                    None => {
                        let target = tab.target.as_ref();
                        let is_foreign = target.is_some_and(|target| target.is_foreign);
                        view.open(tab.shown_url(), is_foreign)
                    }
                }
            }
            Some(Pending::Attach(request)) => request.open_in(&view),
        };
        tab.view = Some(view);
        if opened.is_err() {
            return self.view_failed(id);
        }
        self.apply_theme();
        self.blocker.look_for_tabs();
        self.show_active_page();
    }
}
