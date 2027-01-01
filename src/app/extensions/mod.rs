//! The extensions that the user added: programs of other people, loaded in the profile of the pages.

mod adding;
mod commands;
mod list;
mod silence;
mod store;
mod window;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use self::{
    adding::{Adding, Work},
    window::ExtensionWindow,
};
pub use self::{commands::ExtensionCommand, store::FIRST_REQUEST};
use super::{App, tab::TabId};
use crate::{
    engine::view::View,
    extensions::{adapt::no_longer_new, links::Link},
    platform,
    privacy::site_data::is_extension,
    storage::settings::Extension,
};

pub(super) const GUARD_TIMER: usize = 19;
pub(super) const DOUBT_TIMER: usize = 20;
pub(super) const SILENCE_TIMER: usize = 21;
pub(super) const READING_TIMER: usize = 22;
/// The end of the whole engine is known before.
const DOUBT: u32 = 700;
const GUARD_INTERVAL: u32 = 2_000;
/// The hidden page of the blocker is gone after as many questions without an answer. A busy computer is only slow.
const MAX_SILENCE: u32 = 4;
/// An extension that destroys this page again and again is not here by mistake.
const MAX_REPAIRS: usize = 3;
const REPAIRS_TIME: Duration = Duration::from_secs(300);

#[derive(Default)]
pub struct Extensions {
    known: list::Known,
    adding: Option<Adding>,
    window: Option<ExtensionWindow>,
    /// The one whose small window opens once the tabs have their numbers.
    wanted: Option<String>,
    requests: Vec<store::Request>,
    /// The one that the user wants, until the hidden page of the blocker is ready.
    late: Option<(u32, Link)>,
    last_request: u32,
    /// When the last small window was closed.
    pressed: Option<Instant>,
    /// When the engine loaded the last one.
    loaded: Option<Instant>,
    /// When the user added the last one, until it opens a page.
    added: Option<Instant>,
    /// Whether the engine that runs accepted each of them.
    answers: HashMap<String, bool>,
    /// Those that were asked for a sign of life, and whether they had enough time to answer.
    silent: HashMap<String, bool>,
    /// Questions to the hidden page of the blocker since its last answer.
    silence: u32,
    repairs: Vec<Instant>,
    /// Views that say that the engine ended: the one of a tab, or the hidden page of the blocker.
    ended: Vec<Option<TabId>>,
    is_exit_suggested: bool,
}

/// What was read in an extension when it was added, beside its folder.
fn card(folder: &Path, version: &str) -> PathBuf {
    folder.join(format!("{version}.json"))
}

impl Extensions {
    fn next_request(&mut self) -> u32 {
        self.last_request = (self.last_request + 1) % FIRST_REQUEST;
        FIRST_REQUEST + self.last_request
    }

    fn does(&self, work: &Work) -> bool {
        matches!(&self.adding, Some(Adding::Working(now)) if now == work)
    }

    /// Whether the numbers given to the tabs can be read: the small window has one too, which `ids` then loses.
    pub fn leave_out_window(&self, ids: &mut Vec<i64>) -> bool {
        let Some(window) = &self.window else {
            return true;
        };
        ids.retain(|id| Some(*id) != window.number);
        window.number.is_some()
    }

    pub fn window_view(&self) -> Option<&View> {
        self.window.as_ref()?.view()
    }

    pub fn revision(&self) -> u64 {
        self.known.revision
    }

    /// What the interface shows for a moment: the card that adds one, and the small window.
    pub fn state(&self) -> Value {
        json!({
            "adding": self.adding.as_ref().map(Adding::state),
            "window": self.window.as_ref().map(ExtensionWindow::state),
        })
    }

    /// Another engine knows none of them.
    pub fn forget(&mut self) {
        self.answers.clear();
        self.silent.clear();
        self.ended.clear();
        self.requests.clear();
        self.window = None;
    }

    pub fn blocker_answered(&mut self) {
        self.silence = 0;
    }

    pub fn are_loaded(&self) -> bool {
        self.answers.values().any(|is_loaded| *is_loaded)
    }
}

impl App {
    /// Loads those that are missing one after the other, then the blocker: when two of them stop a request, the engine
    /// only tells the last one.
    pub(super) fn load_extensions(&mut self) {
        let known = &self.extensions.answers;
        let is_missing = |id: &String| !known.contains_key(id) && is_extension(id);
        let mut chosen = self.settings.extensions.iter();
        let next = chosen.find(|one| one.is_on && is_missing(&one.id));
        let Some(Extension {
            id,
            version,
            former,
            ..
        }) = next.cloned()
        else {
            if self.extensions.are_loaded() {
                self.extensions.silence = 0;
                self.window.set_timer(GUARD_TIMER, GUARD_INTERVAL);
            }
            // The rules of the blocker stay while a new one is added.
            if !self.blocker.is_ready() {
                self.load_extension();
            }
            return;
        };
        self.learn_version(&id, &version);
        let folder = self.paths.extensions.join(&id).join(version);
        // The engine forgot them all when Brume closed. Without this file, each start would look like the first one.
        if !self.extensions.does(&Work::Install(id.clone())) {
            let _ = no_longer_new(&folder, former.as_deref());
        }
        let queue = self.queue.clone();
        let wanted = id.clone();
        let started = self.blocker.control().map(|control| {
            control.add_extension(&folder, move |answer| {
                queue.then(move |app| app.extension_answered(wanted, answer));
            })
        });
        if !matches!(started, Some(Ok(()))) {
            self.extension_answered(id, Err(platform::Error::empty()));
        }
    }

    /// An extension can also destroy the hidden page of the blocker. The engine still applies the rules, but nothing counts
    /// nor hides any more, and the engine says nothing of it.
    pub(super) fn look_after_blocker(&mut self) {
        if !self.extensions.are_loaded() {
            return self.window.stop_timer(GUARD_TIMER);
        }
        if self.extensions.silence >= MAX_SILENCE {
            return self.repair_blocker();
        }
        if self.blocker.can_ask() == Some(true) {
            self.extensions.silence += 1;
            self.blocker.are_you_there();
        }
    }

    pub(super) fn repair_blocker(&mut self) {
        self.extensions.silence = 0;
        let repairs = &mut self.extensions.repairs;
        repairs.retain(|moment| moment.elapsed() < REPAIRS_TIME);
        repairs.push(Instant::now());
        if repairs.len() > MAX_REPAIRS {
            self.turn_extensions_off();
        }
        self.blocker.stop();
        self.forget_requests();
        self.start_blocker();
    }

    /// Nothing tells which one it was.
    fn turn_extensions_off(&mut self) {
        for one in &mut self.settings.extensions {
            one.is_on = false;
        }
        if let Some(view) = self.any_page() {
            for one in &self.settings.extensions {
                view.turn_extension(&one.id, false);
            }
        }
        self.extensions.known.revision += 1;
        self.extensions.answers.clear();
        self.save_settings();
        self.toast("extensions-off");
    }

    /// For the engine, the window of a tab is the one of Brume. When an extension closes it, without any permission, the
    /// view says that the whole engine ended, and Brume receives the same message as from the cross.
    pub(super) fn view_ended(&mut self, tab: Option<TabId>) {
        self.extensions.ended.push(tab);
        self.window.set_timer(DOUBT_TIMER, DOUBT);
    }

    pub(super) fn suggest_exit(&mut self) {
        if !self.extensions.are_loaded() {
            return self.request_exit();
        }
        self.extensions.is_exit_suggested = true;
        self.window.set_timer(DOUBT_TIMER, DOUBT);
    }

    /// The engine still runs, or `forget` would have emptied this.
    pub(super) fn end_doubt(&mut self) {
        self.window.stop_timer(DOUBT_TIMER);
        let ended = std::mem::take(&mut self.extensions.ended);
        if std::mem::take(&mut self.extensions.is_exit_suggested) && ended.is_empty() {
            return self.prepare_exit(true);
        }
        for tab in ended {
            match tab {
                Some(id) => match self.tabs.get_mut(id) {
                    Some(tab) if tab.view.is_none() => tab.lose_early_view(),
                    _ => self.close_tab(id),
                },
                None => self.repair_blocker(),
            }
        }
    }

    /// The hidden page of the blocker may be gone. Every tab has the same profile.
    fn any_page(&self) -> Option<&View> {
        let mut views = self.tabs.iter().filter_map(|tab| tab.view.as_ref());
        views.next().or(self.blocker.control())
    }

    fn extension_answered(&mut self, id: String, answer: platform::Result<String>) {
        // The engine makes the identifier with the key of the extension.
        let is_loaded = answer.is_ok_and(|given| given == id);
        self.extensions.known.revision += 1;
        self.extensions.loaded = Some(Instant::now());
        if self.extensions.does(&Work::Install(id.clone())) {
            self.extensions.adding = None;
            if is_loaded {
                self.extensions.added = Some(Instant::now());
                // The user may have pressed its button already.
                if self.extensions.window.is_none() {
                    self.open_panel("extensions");
                }
            } else {
                self.remove_extension(&id);
                self.refuse_extension(adding::refusal("engine"));
            }
        }
        if is_loaded && self.extension(&id).is_some_and(|one| one.former.is_some()) {
            self.change_extension(&id, |one| one.former = None);
        }
        self.extensions.answers.insert(id, is_loaded);
        self.load_extensions();
    }
}
