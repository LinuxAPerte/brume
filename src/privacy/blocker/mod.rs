//! The internal extension that blocks ads and trackers: its files, its filter lists and the
//! messages exchanged with its hidden page.

mod article;
mod files;
mod kept;
mod lists;
mod messages;
mod pages;
mod unknown_tabs;
mod updating;

use std::{
    cell::Cell,
    collections::{BTreeSet, HashMap},
    path::PathBuf,
};

use serde_json::{Value, json};

use super::{
    filters::{Cosmetics, Stats},
    https::HttpsRules,
    links,
};
#[cfg(windows)]
use crate::privacy::phishing::Phishing;
use crate::{engine::view::View, storage::settings::Settings};

pub use article::Article;
pub use files::{
    Prepared, extension_folder, install_lists, prepare, remove_banners, tracker_hosts,
};
pub use messages::{Blocked, Link, Message, Seen, TypedFrame};

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
enum Phase {
    Starting,
    Ready,
    /// The engine refused the extension: pages open without it.
    Failed,
}

pub struct Blocker {
    folder: PathBuf,
    /// The files that the engine loads are written.
    pub has_files: bool,
    /// Hidden page of the extension.
    control: Option<View>,
    phase: Phase,
    cosmetics: Option<Cosmetics>,
    stats: Stats,
    /// Time of the last update, in seconds since 1970.
    updated: Option<u64>,
    updating: bool,
    update_failed: bool,
    /// Lists received during the current update.
    received: HashMap<String, String>,
    /// Frames that have their style sheet, by tab: their address and what it says.
    styled: HashMap<(i64, i64), pages::Styled>,
    /// Requests of tabs that are not linked yet, see `Message::Tabs`.
    waiting: Vec<Blocked>,
    /// The same for what the user types.
    typed: Vec<(i64, TypedFrame)>,
    /// The same for what the user does.
    worked: Vec<(i64, i64, bool)>,
    /// Times that the tabs were asked for since the last new one.
    searches: u32,
    /// Number of changes that the extension has not applied yet.
    unapplied: Cell<usize>,
    /// The hidden page is about to start again: what it is asked now would be lost.
    reloading: bool,
    /// Sites that the user opened in spite of the lists, until the browser is closed.
    opened_anyway: BTreeSet<String>,
}

impl Blocker {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            has_files: false,
            control: None,
            phase: Phase::Starting,
            cosmetics: None,
            stats: Stats::default(),
            updated: None,
            updating: false,
            update_failed: false,
            received: HashMap::new(),
            styled: HashMap::new(),
            waiting: Vec::new(),
            typed: Vec::new(),
            worked: Vec::new(),
            searches: 0,
            unapplied: Cell::new(0),
            reloading: false,
            opened_anyway: BTreeSet::new(),
        }
    }

    pub fn folder(&self) -> &PathBuf {
        &self.folder
    }

    /// Pages can be opened: either the rules are active or they never will be.
    pub fn is_ready(&self) -> bool {
        self.phase != Phase::Starting
    }

    pub fn start(&mut self, control: View) {
        self.phase = Phase::Starting;
        self.control = Some(control);
    }

    /// Closes the hidden page, before the engine stops.
    pub fn stop(&mut self) {
        self.control = None;
        self.phase = Phase::Starting;
        self.updating = false;
        self.received.clear();
        self.waiting.clear();
    }

    pub fn control(&self) -> Option<&View> {
        self.control.as_ref()
    }

    pub fn set_ready(&mut self) {
        self.phase = Phase::Ready;
    }

    /// The engine refused the extension.
    pub fn has_failed(&self) -> bool {
        self.phase == Phase::Failed
    }

    pub fn set_failed(&mut self) {
        self.phase = Phase::Failed;
        self.updating = false;
    }

    pub fn install(&mut self, prepared: Prepared) {
        self.cosmetics = Some(prepared.cosmetics);
        self.stats = prepared.stats;
        self.updated = prepared.updated;
    }

    /// The rules do not follow the last choices of the user yet.
    pub fn is_configuring(&self) -> bool {
        self.phase == Phase::Ready && self.unapplied.get() > 0
    }

    /// The extension starts, and forgets what it was asked before.
    pub fn forget_changes(&mut self) {
        self.unapplied.set(0);
        self.reloading = false;
        self.styled.clear();
    }

    /// The extension has handled one change.
    pub fn end_change(&self) {
        self.unapplied.set(self.unapplied.get().saturating_sub(1));
    }

    fn post(&self, message: &Value) {
        if let Some(control) = &self.control {
            control.post(&message.to_string());
        }
    }

    /// Whether the hidden page can send requests, or `None` if it will never do.
    pub fn can_ask(&self) -> Option<bool> {
        match self.phase {
            _ if self.control.is_none() => None,
            Phase::Failed => None,
            Phase::Starting => Some(false),
            Phase::Ready => Some(!self.reloading),
        }
    }

    pub fn begin_reload(&mut self) {
        self.reloading = true;
    }

    /// Sends a request to a site from the hidden page, with a file or without.
    pub fn ask(&self, message: &Value, file: Option<&[u8]>) -> bool {
        match (&self.control, file) {
            (Some(control), Some(file)) => control.post_bytes(file, &message.to_string()).is_ok(),
            _ => {
                self.post(message);
                true
            }
        }
    }

    /// Sends the choices of the user to the rules.
    pub fn configure(&self, settings: &Settings, https: &HttpsRules) {
        let unblocked: BTreeSet<_> = settings
            .unblocked_sites
            .union(&self.opened_anyway)
            .collect();
        let parameters = if settings.clean_links {
            links::TRACKING_PARAMETERS
        } else {
            &[]
        };
        let http_sites = https
            .enabled
            .then(|| https.exceptions.union(&https.session_exceptions));
        self.unapplied.set(self.unapplied.get() + 1);
        self.post(&json!({
            "op": "configure",
            "blocking": settings.blocker,
            "unblocked": unblocked,
            "turbo": settings.turbo_sites,
            "refusal": settings.refuse_tracking,
            "parameters": parameters,
            "prefix": links::TRACKING_PREFIX,
            "httpSites": http_sites.map(Iterator::collect::<Vec<_>>),
        }));
    }

    /// Names the fake sites to the engine, which asks for a page without waiting for the decision of Brume. The pages that are
    /// fake among those of a shared service stay out: there are more of them than rules, and this service is not the thief.
    #[cfg(windows)]
    pub fn name_fakes(&self, fakes: &mut Phishing) {
        if std::mem::replace(&mut fakes.is_told, true) {
            return;
        }
        let (sites, opened) = fakes.hosts();
        self.unapplied.set(self.unapplied.get() + 1);
        self.post(&json!({ "op": "fakes", "sites": sites, "opened": opened }));
    }

    pub fn open_anyway(&mut self, site: String) {
        self.opened_anyway.insert(site);
    }

    /// Whether a rule stops requests. The other ones allow them, which is not worth counting.
    pub fn is_blocking(&self, rule: usize) -> bool {
        rule <= self.stats.blocking_rules
    }

    /// Description for the settings page.
    pub fn state(&self) -> Value {
        json!({
            "phase": self.phase,
            "updating": self.updating,
            "updateFailed": self.update_failed,
            "updated": self.updated,
            "filters": self.stats.network_filters,
        })
    }
}
