//! State of the browser, and what happens when something changes.

pub mod actions;
mod address;
mod analysis;
mod backdrop;
mod bars;
mod behind;
mod blocking;
mod bookmark_files;
mod bubble;
mod capture;
mod closed;
mod commands;
mod crashes;
mod default_browser;
mod demo;
mod downloads;
mod early;
mod exit;
#[cfg_attr(not(windows), path = "extensions_linux.rs")]
mod extensions;
mod fatal;
mod file_checks;
mod forgotten;
mod free_path;
mod fullscreen;
mod graphics;
mod grouping;
mod handover;
mod helper;
mod importing;
#[cfg(not(windows))]
mod kept_cookies;
mod kept_groups;
mod layout;
mod lifecycle;
mod linking;
mod menu;
mod messengers;
mod navigation;
mod opening;
mod outside;
mod page_dialogs;
mod page_events;
mod parked;
mod picture;
mod policy;
mod preferences;
mod preview;
mod private;
mod proxy_check;
mod quarantine;
mod questions;
mod queue;
mod reading;
mod sandbox;
mod sealing;
mod session;
mod shades;
mod shortage;
mod shortcuts;
mod sign_in;
mod sleep;
mod sleeping;
mod start;
mod state;
mod staying;
mod steering;
mod tab;
mod tab_actions;
mod tabs;
mod tidying;
mod timers;
mod updating;
mod veil;
mod visits;
mod work;
mod zoom;

use std::{path::PathBuf, rc::Rc, time::Duration};

pub use sleep::Delays as SleepDelays;
pub use start::{Ended, keep_styles, start};

use crate::{
    engine::view::View,
    network::proxy::ProxyState,
    platform::{instance::Instance, window::Window},
    privacy::blocker::Blocker,
    storage::{
        account::Account,
        bookmarks::Bookmarks,
        settings::{Settings, Style},
    },
    ui::Icons,
    updates::Updates,
};

/// Options of the command line.
#[derive(Debug, Default, PartialEq)]
pub struct StartOptions {
    pub address: Option<String>,
    pub data_dir: Option<PathBuf>,
    pub debugging_port: Option<u16>,
    /// Added to the command line of the engine, to try what an option does.
    pub engine_options: Option<String>,
    pub scale: Option<f64>,
    /// Stands for the style of the settings.
    pub style: Option<Style>,
    /// What the user chose at the installation: the first one is shown. Brume keeps it and leaves.
    pub chosen_styles: Vec<Style>,
    /// Stands for the times after which the hidden tabs sleep.
    pub sleep_delays: Option<SleepDelays>,
    /// Stands for the time after which a forgotten tab is closed, when the settings ask for it.
    pub forget_after: Option<Duration>,
    /// The tests drive the browser through its standard input.
    pub is_steered: bool,
    /// Brume draws its bars itself.
    pub is_native: bool,
    /// The bars are a page, whatever the settings say.
    pub is_web: bool,
    /// Example pages, without the network and without the data of the user.
    pub is_demo: bool,
    /// Stands for the memory that is left to the computer.
    pub memory_file: Option<PathBuf>,
    /// Stands for the folders where the other browsers keep their data.
    pub browsers_dir: Option<PathBuf>,
    /// Stands for the page of Windows where the person chooses their browser: see `default_browser.rs`.
    pub default_browser: Option<PathBuf>,
    /// Where the times of the steps of the start are written.
    pub timeline: Option<PathBuf>,
}

struct Paths {
    settings: PathBuf,
    bookmarks: PathBuf,
    engine: PathBuf,
    /// Files that wait for an answer.
    waiting: PathBuf,
    /// Copy of the file shared with the sandbox.
    sandbox: PathBuf,
    /// Copies of the files of another browser.
    import: PathBuf,
    groups: PathBuf,
    /// A folder for each extension, with one for each version.
    extensions: PathBuf,
    session: PathBuf,
    #[cfg(not(windows))]
    cookies: PathBuf,
    private: private::PrivatePaths,
}

/// Files that Windows refused to write. The user has been told.
#[derive(Default)]
struct Unsaved {
    settings: bool,
    bookmarks: bool,
}

pub struct App {
    options: StartOptions,
    paths: Paths,
    queue: Rc<queue::Queue>,
    window: Window,
    instance: Instance,
    settings: Settings,
    bookmarks: Bookmarks,
    unsaved: Unsaved,
    policy: Rc<policy::Policy>,
    engine: lifecycle::Engine,
    interface: Option<View>,
    /// The bars that Brume draws itself. The interface above is then only there when it is needed.
    native: Option<bars::Native>,
    blocker: Blocker,
    extensions: extensions::Extensions,
    proxy: ProxyState,
    tabs: tabs::Tabs,
    downloads: downloads::Downloads,
    capture: Option<capture::Capture>,
    captures: u32,
    is_sandbox_open: bool,
    questions: questions::Questions,
    /// `None` while it is loading, or if Windows refuses to read it.
    private: Option<private::Private>,
    private_failed: bool,
    /// `None` while they are loading, or if they cannot be read.
    kept_groups: Option<Vec<kept_groups::KeptGroup>>,
    /// `None` until the file of the last one is read.
    session: Option<session::Session>,
    staying: staying::Staying,
    #[cfg(not(windows))]
    cookies: kept_cookies::KeptCookies,
    default_browser: default_browser::DefaultBrowser,
    /// The loose tabs that were there when the user refused to make groups of them.
    loose_refused: usize,
    /// Changes with the vault.
    vault_revision: u64,
    account: Account,
    /// Number of the last request to VirusTotal.
    last_request: u32,
    importing: importing::Importing,
    updates: Updates,
    menu: Option<menu::Menu>,
    layout: layout::Layout,
    veil: veil::Veil,
    graphics: graphics::Graphics,
    shortage: shortage::Shortage,
    outbox: state::Outbox,
    /// Why the browser stops, when the user did not ask for it.
    failure: Option<fatal::Fatal>,
    icons: Rc<Icons>,
    /// Pages to open once the blocker has applied a change, or to reload when there is no address.
    after_configuration: Vec<(tab::TabId, Option<url::Url>)>,
}

impl App {
    fn handle(&mut self, event: queue::Event) {
        use queue::Event;
        match event {
            Event::Window(event) => self.window_event(event),
            Event::Page(tab, event) => self.page_event(tab, event),
            Event::Stopped(tab, navigation, stop) => self.navigation_stopped(tab, navigation, stop),
            Event::Interface(event) => self.interface_event(event),
            Event::Blocker(event) => self.blocker_event(event),
            Event::EngineExited => self.engine_exited(),
            Event::Then(work) => work(self),
        }
    }

    fn save_settings(&mut self) {
        self.unsaved.settings = self.settings.save(&self.paths.settings).is_err();
        if self.unsaved.settings {
            self.toast("save-failed");
        }
    }

    fn save_bookmarks(&mut self) {
        self.free_pins();
        self.unsaved.bookmarks = self.bookmarks.save(&self.paths.bookmarks).is_err();
        if self.unsaved.bookmarks {
            self.toast("save-failed");
        }
    }

    /// Tries again to write what was refused.
    fn save_again(&mut self) {
        if self.unsaved.settings {
            self.save_settings();
        }
        if self.unsaved.bookmarks {
            self.save_bookmarks();
        }
    }
}
