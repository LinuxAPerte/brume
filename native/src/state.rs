//! What Brume publishes, part by part. `src/app/state.rs` writes it.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use crate::{page_menu::PageMenu, question::Question, shades::Shades};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Window {
    pub maximized: bool,
    pub fullscreen: bool,
    pub focused: bool,
    /// `site` or `window`, when the shared screens do not show the window.
    pub veil: Option<String>,
    /// The window fills the screen since a moment.
    pub notice: Option<FullScreen>,
}

/// Who fills the screen.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FullScreen {
    pub id: u32,
    pub by_page: bool,
    pub site: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Bubble {
    /// Nothing leaves the page any more.
    pub cut: bool,
    /// The hosts that the page still tried to reach, and how many times.
    pub refused: Vec<(String, u64)>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    #[default]
    NewTab,
    Page,
    Settings,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tab {
    pub id: u32,
    pub kind: Kind,
    pub veiled: bool,
    pub title: String,
    pub url: String,
    pub icon: Option<u32>,
    /// The version of what its page looks like.
    pub picture: Option<u32>,
    pub loading: bool,
    pub playing: bool,
    pub muted: bool,
    pub sleep: String,
    /// Its page was closed when the computer had no memory left.
    pub gave_memory: bool,
    pub waiting: bool,
    pub problem: bool,
    pub bubble: bool,
    pub asking: bool,
    /// The group that holds it, in the simple style.
    pub group: Option<u32>,
    /// The pinned site that it shows.
    pub pin: Option<u32>,
    /// Its page changed its title since the user left it.
    pub news: bool,
}

impl Tab {
    /// Its view is closed, or its scripts are stopped.
    pub fn is_asleep(&self) -> bool {
        self.kind == Kind::Page && matches!(self.sleep.as_str(), "suspended" | "closed")
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Group {
    pub id: u32,
    pub name: String,
    pub colour: usize,
    pub is_folded: bool,
}

/// A site that stays at the top of the column.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Pin {
    pub id: u32,
    pub title: String,
    /// The name of the file of its icon.
    pub icon: Option<String>,
    pub veiled: bool,
}

/// A group of the last time, that the user can open again.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub name: String,
    pub colour: usize,
    pub count: u64,
    /// Of its first tabs.
    pub titles: Vec<String>,
}

/// A tab that was closed since Brume was opened.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Closed {
    pub id: u32,
    pub title: String,
    pub url: String,
    /// The name of the file of its icon.
    pub icon: Option<String>,
    /// When, in seconds since 1970, on the clock of the user.
    pub local_time: i64,
    pub is_today: bool,
}

/// The groups that Brume could make.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(default)]
pub struct Possible {
    pub groups: u64,
    pub tabs: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tabs {
    pub list: Vec<Tab>,
    pub active: Option<u32>,
    pub can_reopen: bool,
    pub groups: Vec<Group>,
    pub pins: Vec<Pin>,
    pub possible: Option<Possible>,
    pub kept: Vec<Kept>,
    pub closed_today: Vec<Closed>,
}

impl Tabs {
    pub fn of_pin(&self, pin: u32) -> Option<&Tab> {
        self.list.iter().find(|tab| tab.pin == Some(pin))
    }

    pub fn in_group(&self, group: Option<u32>) -> impl Iterator<Item = &Tab> {
        let tabs = self.list.iter();
        tabs.filter(move |tab| tab.pin.is_none() && tab.group == group)
    }

    /// At the top, the tab in use stays in sight next to a folded label.
    pub fn shown_in(&self, group: &Group) -> impl Iterator<Item = &Tab> {
        let (is_folded, active) = (group.is_folded, self.active);
        let tabs = self.in_group(Some(group.id));
        tabs.filter(move |tab| !is_folded || active == Some(tab.id))
    }

    /// The simple style gives their own place to the pinned tabs and to the folded groups.
    pub fn has_fixed_place(&self, id: u32) -> bool {
        let is_folded = |group| {
            self.groups
                .iter()
                .any(|one| one.id == group && one.is_folded)
        };
        let is_fixed = |tab: &Tab| tab.pin.is_some() || tab.group.is_some_and(is_folded);
        self.list.iter().any(|tab| tab.id == id && is_fixed(tab))
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Problem {
    pub kind: String,
    pub error: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Sealed {
    pub host: String,
    pub kind: String,
    pub count: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Page {
    pub kind: Kind,
    pub title: String,
    pub url: String,
    pub site: Option<String>,
    pub origin: Option<String>,
    pub connection: String,
    pub loading: bool,
    pub painted: bool,
    /// The version of what it looked like, until it is drawn again.
    pub picture: Option<u32>,
    pub problem: Option<Problem>,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub zoom: f64,
    /// Where the search is, and how many results it has.
    pub found: Option<(u32, u32)>,
    pub blocked: u64,
    /// The addresses that were blocked, and how many times.
    pub blocked_hosts: Vec<(String, u64)>,
    pub blocker_off: bool,
    /// What the user chose for this site.
    pub kept: bool,
    pub veiled: bool,
    pub turbo: bool,
    pub http_allowed: bool,
    /// What it was given or refused.
    pub permissions: Option<BTreeMap<String, bool>>,
    pub bookmark: Option<u32>,
    /// What the page tried to send while the user was typing.
    pub sealed: Vec<Sealed>,
    /// The window that the page tried to open.
    pub blocked_window: Option<String>,
    pub bubble: Option<Bubble>,
}

fn is_on() -> bool {
    true
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub language: String,
    pub tab_layout: String,
    pub sidebar_collapsed: bool,
    pub blocker: bool,
    pub https_only: bool,
    #[serde(default = "is_on")]
    pub forget_sites: bool,
    /// Something can stay for the next start.
    #[serde(default = "is_on")]
    pub can_keep: bool,
    /// The card of the tab where the mouse rests.
    #[serde(default = "is_on")]
    pub hover_preview: bool,
    pub mullvad: bool,
    pub proxy_host: String,
    pub proxy_port: u16,
    pub system: String,
    pub style: String,
    pub search_name: String,
    /// The colours of the simple style that come from the one of the user: in the light, then in the dark.
    pub shades: Option<[Shades; 2]>,
    /// In the column of the simple style.
    pub tab_height: f64,
    /// The buttons of the simple style that the user kept.
    pub bar_buttons: Vec<String>,
}

impl Settings {
    pub fn is_vertical(&self) -> bool {
        self.tab_layout == "vertical"
    }

    pub fn is_simple(&self) -> bool {
        self.style == "simple"
    }

    pub fn has_button(&self, name: &str) -> bool {
        self.bar_buttons.iter().any(|button| button == name)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Download {
    pub id: u32,
    pub name: Option<String>,
    pub host: Option<String>,
    pub state: String,
    pub received: f64,
    pub total: Option<f64>,
    /// A program, or a file that can hold one.
    pub can_harm: bool,
    /// The server said how long the file is.
    pub is_end_known: bool,
    pub can_resume: bool,
    pub can_retry: bool,
    /// The user keeps a dangerous file, which goes to its folder.
    pub is_moving: bool,
    pub inspection: Option<Inspection>,
    /// What VirusTotal said of it.
    pub analysis: Option<Analysis>,
}

/// What was read in a file that can harm the computer.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Inspection {
    pub state: String,
    pub sha256: String,
    pub signature: Signature,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Signature {
    pub state: String,
    pub signer: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Analysis {
    pub state: String,
    pub flagged: u64,
    pub engines: u64,
    /// Seconds since 1970 on the clock of the user.
    pub local_date: Option<i64>,
    pub reason: String,
    pub can_send: bool,
}

/// How VirusTotal can be used.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Account {
    pub is_on: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Login {
    pub id: u32,
    pub origin: String,
    pub username: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Vault {
    pub logins: Vec<Login>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Bookmark {
    pub id: u32,
    pub title: String,
    pub url: String,
    pub folder: String,
    /// The name of the file of its icon.
    pub icon: Option<String>,
}

/// Everything that is known. Parts that nothing uses yet are left out.
#[derive(Debug, Clone, Default)]
pub struct State {
    pub window: Window,
    pub tabs: Tabs,
    pub page: Option<Page>,
    pub settings: Settings,
    pub downloads: Vec<Download>,
    pub vault: Vault,
    pub bookmarks: Vec<Bookmark>,
    /// Pages were imported from another browser.
    pub has_history: bool,
    pub proxy: String,
    /// Whether the sandbox of the system can be opened: `ready`, `busy` or `missing`.
    pub sandbox: String,
    pub analysis: Account,
    /// It waits for its answer.
    pub question: Option<Question>,
    /// The user clicked with the right button.
    pub menu: Option<PageMenu>,
}

impl State {
    /// Replaces a part.
    pub fn set(&mut self, part: &str, value: Value) -> serde_json::Result<()> {
        match part {
            "window" => self.window = serde_json::from_value(value)?,
            "tabs" => self.tabs = serde_json::from_value(value)?,
            "page" => self.page = serde_json::from_value(value)?,
            "settings" => self.settings = serde_json::from_value(value)?,
            "downloads" => self.downloads = serde_json::from_value(value)?,
            "vault" => self.vault = serde_json::from_value(value)?,
            "bookmarks" => self.bookmarks = serde_json::from_value(value)?,
            "import" => self.has_history = value["pages"].as_u64().is_some_and(|count| count > 0),
            // A question that is not known here is for the page of the interface. The one before it must not stay: the
            // answer would go to the new one.
            "question" => {
                self.question = serde_json::from_value(value).unwrap_or(Some(Question::Other));
            }
            "menu" => self.menu = serde_json::from_value(value)?,
            "proxy" => self.proxy = serde_json::from_value(value)?,
            "sandbox" => self.sandbox = serde_json::from_value(value)?,
            "analysis" => self.analysis = serde_json::from_value(value)?,
            _ => {}
        }
        Ok(())
    }
}
