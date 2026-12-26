//! The internal extension that blocks ads and trackers: its files, its filter lists and the
//! messages exchanged with its hidden page.

mod files;
mod kept;
mod lists;

use std::{
    cell::Cell,
    collections::{BTreeSet, HashMap, HashSet},
    path::PathBuf,
};

use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    filters::{Cosmetics, Stats},
    https::HttpsRules,
    links,
    sealed::Typed,
};
use crate::{engine::view::View, storage::settings::Settings, updates::Fetched};

pub use files::{Prepared, extension_folder};

/// Linking a tab takes a few milliseconds, during which few requests can be blocked.
const MAX_WAITING: usize = 500;
/// The views usually agree with the tabs of the extension after one or two searches.
const MAX_SEARCHES: u32 = 50;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
enum Phase {
    Starting,
    Ready,
    /// The engine refused the extension: pages open without it.
    Failed,
}

/// What the hidden page sends.
#[derive(Debug, Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum Message {
    Ready,
    Configured,
    Tabs {
        ids: Vec<i64>,
    },
    List {
        name: String,
        text: String,
    },
    Updated {
        failed: usize,
    },
    Blocked {
        requests: Vec<Blocked>,
    },
    Elements {
        tab: i64,
        frame: i64,
        address: String,
        classes: Vec<String>,
        ids: Vec<String>,
        /// The document has just started.
        #[serde(rename = "isNew")]
        is_new: bool,
    },
    /// Answer to `look_at`.
    Seen(Seen),
    /// What waits in the fields of a frame.
    Typed {
        tab: i64,
        #[serde(flatten)]
        frame: TypedFrame,
    },
    /// The user did something in a frame, or wrote something in it.
    Worked {
        tab: i64,
        frame: i64,
        #[serde(rename = "isWritten")]
        is_written: bool,
    },
    Link(Link),
    /// The user sent what they typed, at this time in milliseconds.
    Sent {
        tab: i64,
        frame: i64,
        at: i64,
    },
    /// Answer to `read_fields`, with the frames that are still there.
    Fields {
        id: u32,
        tab: i64,
        frames: Vec<TypedFrame>,
    },
    /// Answer to a request of `updates`.
    Fetched(Fetched),
    /// Answer to `ask`. The status is 0 when there is none.
    Answer {
        id: u32,
        status: u16,
        text: String,
    },
    Error {
        op: String,
        text: String,
    },
}

/// The user opened a link in a tab.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub tab: i64,
    pub address: String,
    pub text: String,
    /// Site of the frame that holds it, empty when it is not known. Not given when it is the page itself.
    pub from: Option<String>,
    #[serde(default)]
    pub is_in_front: bool,
}

/// What would be lost if a page was stopped now.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seen {
    pub tab: i64,
    /// Given with the question.
    pub turn: u32,
    /// A sound, a video or a call goes on, or the user has filled a field.
    pub is_busy: bool,
    /// The page has a drawing made by its scripts, or a film that could not go on.
    pub draws: bool,
    /// Milliseconds since the user last touched the page.
    pub quiet: f64,
    /// The page holds something that would not come back with it.
    pub is_unique: bool,
    /// The page still has a link with the one that opened it.
    pub has_opener: bool,
    /// Place of the user in the page.
    pub x: f64,
    pub y: f64,
    /// What the site keeps for this tab only, as JSON, unless it is too long.
    pub storage: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Blocked {
    pub tab: i64,
    pub rule: usize,
    pub address: String,
    /// The page itself was blocked, not one of its parts.
    pub page: bool,
}

#[derive(Debug, Deserialize)]
pub struct TypedFrame {
    pub frame: i64,
    /// Host of the page in the frame.
    pub site: String,
    pub typed: Vec<Typed>,
    /// The user went into one of its fields.
    #[serde(default)]
    pub used: bool,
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

    /// Asks what is typed now in some frames, before the answer `Message::Fields`.
    pub fn read_fields(&self, id: u32, tab: i64, frames: &[i64]) {
        self.post(&json!({ "op": "read-fields", "id": id, "tab": tab, "frames": frames }));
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
            "parameters": parameters,
            "prefix": links::TRACKING_PREFIX,
            "httpSites": http_sites.map(Iterator::collect::<Vec<_>>),
        }));
    }

    /// Keeps a request until its tab is known.
    pub fn wait_for_tab(&mut self, request: Blocked) {
        if self.waiting.len() < MAX_WAITING {
            self.waiting.push(request);
        }
    }

    pub fn may_look_again(&self) -> bool {
        self.searches < MAX_SEARCHES
    }

    pub fn take_waiting(&mut self) -> Vec<Blocked> {
        std::mem::take(&mut self.waiting)
    }

    /// The user types in a tab that is not known yet.
    pub fn keep_typed(&mut self, tab: i64, frame: TypedFrame) {
        let is_same = |known: &(i64, TypedFrame)| known.0 == tab && known.1.frame == frame.frame;
        self.typed.retain(|known| !is_same(known));
        if self.typed.len() < MAX_WAITING {
            self.typed.push((tab, frame));
        }
        self.look_for_tabs();
    }

    pub fn take_typed(&mut self) -> Vec<(i64, TypedFrame)> {
        std::mem::take(&mut self.typed)
    }

    /// The user does something in a tab that is not known yet.
    pub fn keep_worked(&mut self, tab: i64, frame: i64, is_written: bool) {
        if self.worked.len() < MAX_WAITING {
            self.worked.push((tab, frame, is_written));
        }
        self.look_for_tabs();
    }

    pub fn take_worked(&mut self) -> Vec<(i64, i64, bool)> {
        std::mem::take(&mut self.worked)
    }

    pub fn open_anyway(&mut self, site: String) {
        self.opened_anyway.insert(site);
    }

    /// Asks for the identifiers of the open tabs, to link them with ours.
    pub fn look_for_tabs(&mut self) {
        self.searches = 0;
        self.look_again();
    }

    /// Asks once more, unless that is useless.
    pub fn look_again(&mut self) {
        self.searches += 1;
        self.post(&json!({ "op": "tabs" }));
    }

    pub fn update_if_due(&mut self) {
        if lists::is_due(self.updated) {
            self.update();
        }
    }

    /// Downloads the lists again.
    pub fn update(&mut self) {
        if self.updating || self.phase != Phase::Ready {
            return;
        }
        self.updating = true;
        self.received.clear();
        self.post(&json!({ "op": "update", "lists": lists::LISTS }));
    }

    pub fn receive(&mut self, name: String, text: String) {
        if self.updating {
            self.received.insert(name, text);
        }
    }

    /// Ends the download and returns the lists to install, if there is something new.
    pub fn end_download(&mut self, failed: usize) -> Option<HashMap<String, String>> {
        self.update_failed = failed > 0;
        let received = std::mem::take(&mut self.received);
        if received.is_empty() {
            self.updating = false;
            return None;
        }
        Some(received)
    }

    pub fn end_update(&mut self) {
        self.updating = false;
    }

    /// Whether a rule stops requests. The other ones allow them, which is not worth counting.
    pub fn is_blocking(&self, rule: usize) -> bool {
        rule <= self.stats.blocking_rules
    }

    /// Hides in a frame the elements named by the lists.
    pub fn hide(&self, tab: i64, frame: i64, address: &str, classes: &[String], ids: &[String]) {
        let Some(cosmetics) = &self.cosmetics else {
            return;
        };
        let css = cosmetics.css_for(address, classes, ids);
        if !css.is_empty() {
            self.post(&json!({ "op": "hide", "tab": tab, "frame": frame, "css": css }));
        }
    }

    /// Draws the lists of a page inside it, instead of a window for each. In all its frames without `frame`.
    pub fn draw_lists(&self, tab: i64, frame: Option<i64>, in_page: bool) {
        self.post(&json!({ "op": "lists", "tab": tab, "frame": frame, "in_page": in_page }));
    }

    /// Asks what goes on in a page. There is no answer when the page cannot be read.
    pub fn look_at(&self, tab: i64, turn: u32) {
        self.post(&json!({ "op": "look", "tab": tab, "turn": turn }));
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

/// Writes the extension from the stored lists. Slow: meant for a worker thread.
pub fn prepare(folder: &std::path::Path) -> std::io::Result<Prepared> {
    files::prepare(folder)
}

/// Hosts that only exist for ads and tracking. Slow: meant for a worker thread.
pub fn tracker_hosts(folder: &std::path::Path) -> HashSet<String> {
    lists::tracker_hosts(&lists::load(folder).0)
}

/// Stores new lists, then does the same as `prepare`.
pub fn install_lists(
    folder: &std::path::Path,
    received: HashMap<String, String>,
) -> std::io::Result<Prepared> {
    lists::store(folder, received)?;
    files::prepare(folder)
}
