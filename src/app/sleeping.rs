//! Tabs that are not shown use less and less memory: first the engine keeps less for them, then their view
//! is closed until the user comes back. The scripts of a page that cannot be closed stop later.
//!
//! Nothing is done to a page that is in use. Before each step, the extension looks at what goes on in the
//! page: without an answer, the page stays as it is.

use std::time::{Duration, Instant};

use url::Url;

use super::{
    App,
    messengers::is_messenger,
    opening::Pending,
    questions::origin_of,
    sleep::{Delays, Place, Step},
    tab::{Tab, TabId},
};
use crate::{
    engine::{requests::Permission, view::Visits},
    privacy::{blocker::Seen, site::site_of},
    storage::settings::MemorySaver,
};

pub(super) const SLEEP_TIMER: usize = 7;
/// Time between two looks at the tabs.
const INTERVAL: Duration = Duration::from_secs(5);
const SOON: Duration = Duration::from_secs(60);

impl App {
    fn delays(&self) -> Option<Delays> {
        let chosen = Delays::of(self.settings.memory_saver)?;
        Some(self.options.sleep_delays.unwrap_or(chosen))
    }

    fn delays_of(&self, tab: &Tab) -> Option<Delays> {
        let is_wanted = || tab.sleep.is_wanted || self.is_forgotten(tab);
        let usual = || is_wanted().then(|| Delays::of(MemorySaver::default()))?;
        let delays = self.delays().or_else(usual)?;
        let is_chosen = self.shortage.hurries(tab.id);
        Some(if is_chosen {
            delays.when_short()
        } else {
            delays
        })
    }

    fn is_on_screen(&self, tab: &Tab) -> bool {
        self.tabs.active_id() == Some(tab.id) && !self.layout.is_minimized
    }

    /// Furthest step that this tab can reach without losing anything that the browser knows of.
    pub(super) fn deepest_step(&self, tab: &Tab) -> Step {
        let Ok(url) = Url::parse(&tab.url) else {
            return Step::Awake;
        };
        let is_excluded =
            site_of(&url).is_none_or(|site| self.settings.awake_sites.contains(&site));
        let is_asking = tab.dialog.is_some()
            || tab.outside.is_some()
            || self.questions.sign_ins.is_asking(tab.id)
            || self.questions.for_tab(tab.id).is_some();
        // A page could not be opened again through a wire that is cut.
        let is_cut = tab.is_cut();
        let is_used = is_cut || tab.playing || tab.loading || tab.is_capturing || tab.is_closing;
        if is_excluded || is_asking || is_used || self.downloads.need_tab(tab.id) {
            return Step::Awake;
        }
        let answers = origin_of(&tab.url).map(|origin| self.permissions_of(&origin));
        let notifies =
            answers.is_some_and(|answers| answers.get(&Permission::Notifications) == Some(&true));
        if is_messenger(&url) || notifies {
            return Step::Light;
        }
        // Its view is gone already, and nothing was being written in the page.
        if tab.sleep.step == Step::Closed {
            return Step::Closed;
        }
        let is_linked =
            |other: &Tab| other.opener == Some(tab.id) && other.has_opener && other.view.is_some();
        let is_active = self.tabs.active_id() == Some(tab.id);
        // Nothing could bring back exactly the same page. One that the user has not read yet may have used up
        // an address that only works once.
        let is_unique = !tab.was_chosen
            || tab.work.needs_view(&url)
            || tab
                .sleep
                .place
                .as_ref()
                .is_some_and(|place| place.storage.is_none());
        if is_active || is_unique || tab.has_opener || self.tabs.iter().any(is_linked) {
            return Step::Suspended;
        }
        Step::Closed
    }

    /// The view of this tab is about to go away, unless the user comes back.
    pub(super) fn will_close_soon(&self, tab: &Tab) -> bool {
        let (Some(hidden), Some(delays)) = (tab.sleep.hidden_since, self.delays_of(tab)) else {
            return false;
        };
        let is_soon = hidden.elapsed() + SOON >= delays.closed;
        is_soon && tab.view.is_some() && self.deepest_step(tab) == Step::Closed
    }

    /// Step that a hidden tab should be at, or `None` when it is on screen or has no view.
    fn wanted_step(&self, tab: &Tab) -> Option<Step> {
        self.step_with(tab, self.delays_of(tab)?)
    }

    /// Whether this tab could give memory back now if the computer had almost none left. A bubble keeps its usual delays.
    pub(super) fn would_go_further(&self, tab: &Tab) -> bool {
        let step = |delays: Delays| self.step_with(tab, delays);
        let hurried = self.delays().and_then(|delays| step(delays.when_short()));
        let is_sooner = hurried > self.delays().and_then(step) && hurried > Some(tab.sleep.step);
        is_sooner && tab.bubble.is_none()
    }

    fn step_with(&self, tab: &Tab, delays: Delays) -> Option<Step> {
        let hidden = tab.sleep.hidden_since?.elapsed();
        if tab.view.is_none() || self.is_on_screen(tab) {
            return None;
        }
        let is_last_left = self.tabs.last_left() == Some(tab.id);
        let deepest = self.deepest_step(tab);
        Some(delays.step_after(hidden, is_last_left, deepest))
    }

    /// Called every few seconds.
    pub(super) fn let_tabs_sleep(&mut self) {
        self.look_at_memory();
        self.close_forgotten_tabs();
        let tabs: Vec<_> = self.tabs.iter().map(|tab| tab.id).collect();
        for id in tabs {
            let Some(tab) = self.tabs.get(id) else {
                continue;
            };
            if self.is_on_screen(tab) || self.delays_of(tab).is_none() {
                self.wake_page(id);
                continue;
            }
            if let Some(tab) = self.tabs.get_mut(id) {
                tab.sleep.hidden_since.get_or_insert_with(Instant::now);
            }
            self.go_on_sleeping(id);
        }
        self.renew_graphics_if_useful();
    }

    /// The user does not want to wait for the usual delays.
    pub(super) fn put_to_sleep(&mut self, id: TabId) {
        if self.tabs.active_id() == Some(id) {
            let next = self
                .tabs
                .last_left()
                .filter(|&left| self.tabs.get(left).is_some());
            match next.or_else(|| self.tabs.neighbour(1)) {
                Some(next) if next != id => self.select_tab(next),
                _ => self.new_tab(),
            }
        }
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.sleep.is_wanted = true;
        }
        let long_ago = (self.tabs.get(id))
            .and_then(|tab| self.delays_of(tab))
            .map(|delays| delays.last_closed.max(delays.closed));
        if let (Some(tab), Some(long_ago)) = (self.tabs.get_mut(id), long_ago) {
            tab.sleep.hidden_since = Instant::now().checked_sub(long_ago);
            tab.sleep.forget_looks();
        }
        self.go_on_sleeping(id);
    }

    fn go_on_sleeping(&mut self, id: TabId) {
        let Some(tab) = self.tabs.get(id) else { return };
        let Some(wanted) = self.wanted_step(tab) else {
            return;
        };
        let step = tab.sleep.step;
        if (step == Step::Suspended || tab.sleep.is_being_pictured()) && wanted == Step::Closed {
            // Nothing changed in the page since it was stopped.
            return self.ask_to_close_view(id);
        }
        if wanted == Step::Awake {
            return self.wake_page(id);
        }
        let patience = self.delays_of(tab).map(Delays::patience);
        let is_early = |time: Instant| patience.is_some_and(|patience| time.elapsed() < patience);
        if wanted <= step || tab.sleep.looked_at.is_some_and(is_early) {
            return;
        }
        // Without its number, the page cannot be looked at.
        if let Some(number) = tab.extension_id {
            self.blocker.look_at(number, tab.sleep.turn);
        }
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.sleep.looked_at = Some(Instant::now());
        }
    }

    /// The extension has looked at a page.
    pub(super) fn page_seen(&mut self, seen: Seen) {
        let known =
            |tab: &&mut Tab| tab.extension_id == Some(seen.tab) && tab.sleep.turn == seen.turn;
        let Some(tab) = self.tabs.iter_mut().find(known) else {
            return;
        };
        tab.has_opener = seen.has_opener;
        let id = tab.id;
        let (Some(tab), true) = (self.tabs.get(id), !seen.is_busy) else {
            return self.wake_page(id);
        };
        if self
            .wanted_step(tab)
            .is_none_or(|step| step <= tab.sleep.step)
        {
            return;
        }
        if let Some(tab) = self.tabs.get_mut(id) {
            let former = tab.sleep.place.take();
            let left = former.filter(|place| tab.sleep.is_unseen && place.url == tab.url);
            let (x, y) = left.map_or((seen.x, seen.y), |place| (place.x, place.y));
            tab.sleep.place = Some(Place {
                url: tab.url.clone(),
                x,
                y,
                storage: seen.storage.filter(|_| !seen.is_unique),
            });
            // Another look precedes the next step.
            tab.sleep.looked_at = None;
            if let Some(view) = &tab.view {
                view.set_light(true);
            }
            tab.sleep.step = Step::Light;
        }
        match self.tabs.get(id).and_then(|tab| self.wanted_step(tab)) {
            Some(Step::Closed) => self.ask_to_close_view(id),
            Some(Step::Suspended) => self.suspend(id),
            Some(Step::Awake | Step::Light) | None => {}
        }
    }

    fn suspend(&mut self, id: TabId) {
        let queue = self.queue.clone();
        let view = self.tabs.get(id).and_then(|tab| tab.view.as_ref());
        let _ = view.map(|view| {
            view.suspend(move |is_suspended| {
                queue.then(move |app| {
                    if is_suspended {
                        app.page_suspended(id);
                    }
                });
            })
        });
        if let Some(tab) = self.tabs.get_mut(id) {
            // The engine can refuse.
            tab.sleep.looked_at = Some(Instant::now());
        }
    }

    fn page_suspended(&mut self, id: TabId) {
        let Some(tab) = self.tabs.get(id) else { return };
        if self
            .wanted_step(tab)
            .is_none_or(|step| step < Step::Suspended)
        {
            // The user came back meanwhile.
            return self.wake_page(id);
        }
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.sleep.step = Step::Suspended;
        }
    }

    fn ask_to_close_view(&mut self, id: TabId) {
        if !self.waits_for_picture(id) {
            self.ask_for_visits(id);
        }
    }

    /// The pages before and after this one are known by the view: they are asked for first.
    pub(super) fn ask_for_visits(&mut self, id: TabId) {
        let queue = self.queue.clone();
        if let Some(view) = self.tabs.get(id).and_then(|tab| tab.view.as_ref()) {
            view.visits(move |visits| {
                queue.then(move |app| {
                    if let Some(visits) = visits {
                        app.close_view(id, visits);
                    }
                });
            });
        }
    }

    fn close_view(&mut self, id: TabId, visits: Visits) {
        let Some(tab) = self.tabs.get(id) else { return };
        // The user may have come back meanwhile.
        if self.wanted_step(tab) != Some(Step::Closed) {
            return;
        }
        let can_speak = tab.sealing.can_speak();
        let is_hurried = self.shortage.hurries(id);
        self.shortage.release(id);
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.sleep.gave_memory = is_hurried;
            tab.keep_visits(visits);
        }
        if !can_speak {
            return self.view_closed(id);
        }
        // The page can have kept what was typed in it, and send it as it goes.
        self.part_with_view(id, move |app| {
            app.view_closed(id);
            if app.tabs.active_id() == Some(id) {
                // The user came back meanwhile.
                app.bring_tab(id);
            }
        });
    }

    fn view_closed(&mut self, id: TabId) {
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.lose_view();
            tab.pending = Some(Pending::Open);
            tab.sleep.step = Step::Closed;
            tab.sleep.pictured = None;
        }
    }

    /// The page can use all the memory that it needs. A closed view is made again by `wake_tab`.
    pub(super) fn wake_page(&mut self, id: TabId) {
        self.shortage.release(id);
        let is_shown = self.tabs.active_id() == Some(id);
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        tab.sleep.hidden_since = None;
        tab.sleep.is_wanted = false;
        tab.sleep.forget_looks();
        if let (Some(view), true) = (&tab.view, tab.sleep.step != Step::Awake) {
            if tab.sleep.is_being_pictured() {
                view.run_scripts();
            }
            view.set_light(false);
            view.resume();
            // The page did not leave: its picture is of no use, nor its place.
            if !tab.sleep.is_unseen {
                tab.sleep.place = None;
            }
            tab.sleep.pictured = None;
            tab.sleep.picture = None;
            tab.preview.forget();
            self.icons.forget_picture(id);
        }
        tab.sleep.step = Step::Awake;
        if is_shown && std::mem::take(&mut tab.sleep.is_unseen) && tab.painted {
            self.find_place_again(id);
        }
    }

    pub(super) fn start_sleep_timer(&self) {
        let patience = self.options.sleep_delays.map(Delays::patience);
        let interval = patience.map_or(INTERVAL, |patience| patience.min(INTERVAL));
        self.window
            .set_timer(SLEEP_TIMER, interval.as_millis() as u32);
    }
}
