//! The start of the program, until the engine is asked to start.

use std::{cell::RefCell, fs, io, panic, path::PathBuf, rc::Rc, thread};

use super::{
    App, Paths, StartOptions, Unsaved,
    bars::{Bars, Native},
    downloads::Downloads,
    fatal::Fatal,
    importing::Importing,
    layout::Layout,
    lifecycle::{Engine, Phase},
    policy::{Client, Policy, Source},
    private::PrivatePaths,
    questions::Questions,
    queue::{Event, Queue},
    shortage::Shortage,
    state::Outbox,
    tab::Kind,
    tabs::Tabs,
};
use crate::{
    engine::{environment, view::PAGE_PROFILE},
    import,
    network::proxy::ProxyState,
    platform::{
        instance::{self, Start},
        shell,
        window::{self, Window, WindowEvent},
    },
    privacy::{
        blocker::{self, Blocker},
        https::HttpsRules,
        site_data,
    },
    storage::{
        account::Account,
        bookmarks::Bookmarks,
        settings::{Language, Settings, Style},
    },
    timeline::mark,
    ui::Icons,
    updates::Updates,
};

const SETTINGS: &str = "settings.json";

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Handles everything that waits in the queue. Does nothing when called from the inside: the outer
/// call goes on with the new events.
fn drain() {
    APP.with(|app| {
        let Ok(mut app) = app.try_borrow_mut() else {
            return;
        };
        let Some(app) = app.as_mut() else { return };
        let queue = app.queue.clone();
        let mut busy = false;
        while let Some(event) = queue.next() {
            app.handle(event);
            busy = true;
        }
        if busy {
            app.publish();
        }
    });
}

/// What is left to do once the browser is closed.
#[derive(Default)]
pub struct Ended {
    /// Those received too late to be opened. An empty one only opens Brume.
    pub addresses: Vec<String>,
    /// The folder of the version that takes the place of this one.
    #[cfg(windows)]
    pub update: Option<PathBuf>,
}

/// Runs the browser until its window is closed. The error is ready to be shown.
pub fn start(mut options: StartOptions) -> Result<Ended, String> {
    let system = |fatal: Fatal| fatal.text(Language::System);
    let data_dir = options
        .data_folder()
        .ok_or_else(|| system(Fatal::NoUserFolder))?;
    if !environment::accepts_folder(&data_dir) {
        return Err(system(Fatal::LongDataFolder(data_dir)));
    }
    let unusable = |reason| system(Fatal::NoDataFolder(data_dir.clone(), reason));
    fs::create_dir_all(&data_dir).map_err(|error| unusable(error.to_string()))?;
    let address = options.address.clone().unwrap_or_default();
    let instance = match instance::start(&data_dir, &address) {
        Ok(Start::First(instance)) => instance,
        Ok(Start::HandedOver) => return Ok(Ended::default()),
        Ok(Start::Busy) => return Err(system(Fatal::AlreadyRunning)),
        Err(error) => return Err(unusable(error.message())),
    };
    mark("the data folder is held");
    let paths = Paths {
        settings: data_dir.join(SETTINGS),
        bookmarks: data_dir.join("bookmarks.json"),
        engine: data_dir.join("engine"),
        waiting: data_dir.join("waiting"),
        sandbox: data_dir.join("sandbox"),
        import: data_dir.join("import"),
        groups: data_dir.join("groups.bin"),
        extensions: data_dir.join("extensions"),
        session: data_dir.join("session.bin"),
        #[cfg(not(windows))]
        cookies: data_dir.join("cookies.bin"),
        private: PrivatePaths {
            vault: data_dir.join("vault.bin"),
            history: data_dir.join("history.bin"),
            journal: data_dir.join("imports.bin"),
        },
    };
    // Before the window: these errors must stop everything.
    let mut settings = Settings::load(&paths.settings)
        .map_err(|error| system(Fatal::Settings(paths.settings.clone(), error.to_string())))?;
    if let Some(style) = options.style {
        settings.show_in(style);
    }
    options.is_native = options.draws_bars(&settings);
    if options.is_demo {
        // Its own folders, which go away with it.
        settings.download_folder = Some(data_dir.clone());
        settings.welcomed = true;
        settings.arrived = env!("CARGO_PKG_VERSION").into();
        options.browsers_dir = Some(data_dir.join("browsers"));
    }
    let language = settings.language;
    let chosen = |fatal: Fatal| fatal.text(language);
    if environment::installed_version().is_none() {
        return Err(chosen(Fatal::NoWebView));
    }
    mark("the settings are read and the engine is found");
    let bookmarks = Bookmarks::load(&paths.bookmarks)
        .map_err(|error| chosen(Fatal::Bookmarks(paths.bookmarks.clone(), error.to_string())))?;
    let queue = Queue::new();
    let window = {
        let queue = queue.clone();
        Window::create(settings.window, options.scale, move |event| {
            // The queue is what sends `Wake`: pushing it again would never end.
            if event != WindowEvent::Wake {
                queue.push(Event::Window(event));
            }
            drain();
        })
        .map_err(|error| chosen(Fatal::Window(error.message())))?
    };
    mark("the window is created");
    queue.set_waker(window.waker());
    instance.accept(&window);
    let https = HttpsRules {
        enabled: settings.https_only,
        exceptions: settings.http_sites.clone(),
        ..Default::default()
    };
    let mut app = App {
        policy: Policy::new(https, queue.clone()),
        engine: Engine::default(),
        interface: None,
        native: None,
        blocker: Blocker::new(data_dir.join("blocker")),
        extensions: Default::default(),
        proxy: ProxyState::Off,
        tabs: Tabs::default(),
        downloads: Downloads::default(),
        capture: None,
        captures: 0,
        is_sandbox_open: false,
        questions: Questions::default(),
        private: None,
        private_failed: false,
        kept_groups: None,
        session: None,
        staying: super::staying::Staying::default(),
        #[cfg(not(windows))]
        cookies: Default::default(),
        default_browser: super::default_browser::DefaultBrowser::default(),
        loose_refused: 0,
        vault_revision: 0,
        account: Account::load(data_dir.join("virustotal.bin")),
        last_request: 0,
        importing: Importing::default(),
        updates: Updates::new(data_dir.join("updates")),
        menu: None,
        layout: Layout::default(),
        veil: super::veil::Veil::default(),
        graphics: super::graphics::Graphics::default(),
        shortage: Shortage::default(),
        outbox: Outbox::default(),
        after_configuration: Vec::new(),
        icons: Rc::new(Icons::new(data_dir.join("icons"))),
        bookmarks,
        unsaved: Unsaved::default(),
        failure: None,
        options,
        paths,
        queue,
        window,
        instance,
        settings,
    };
    // A former session may have ended before its answers.
    app.empty_quarantine();
    app.empty_sandbox();
    import::forget_copies(&app.paths.import);
    app.apply_theme();
    if app.options.is_native {
        app.open_first_tab();
        let client = Client {
            source: Source::Interface,
            policy: app.policy.clone(),
            queue: app.queue.clone(),
            wire: None,
        };
        let icons = app.icons.clone();
        let bars = Bars::open(&app.window, client, app.theme_of_bars(), &data_dir, icons)
            .map_err(|error| chosen(Fatal::Window(error.message())));
        app.native = Some(Native::new(bars?));
        // The window is drawn before the engine starts.
        app.publish();
    }
    // The window is on the screen before a page, the interface or the bars can have the keyboard.
    let client: Rc<dyn crate::engine::ViewClient> = Rc::new(Client {
        source: Source::Interface,
        policy: app.policy.clone(),
        queue: app.queue.clone(),
        wire: None,
    });
    #[cfg(target_os = "linux")]
    crate::engine::keys::listen(app.window.widget(), &client);
    #[cfg(windows)]
    crate::engine::keys::listen_at_the_door(app.window.widget(), &client);
    app.window.show(
        app.settings
            .window
            .is_some_and(|placement| placement.maximized),
    );
    mark("the window is shown");
    if !app.options.is_native {
        app.open_first_tab();
    } else if app
        .tabs
        .active()
        .is_some_and(|tab| tab.kind == Kind::NewTab)
    {
        app.focus_address();
    }
    if !app.options.is_demo {
        app.load_private_data();
    }
    app.learn_extensions();
    if app.options.is_steered {
        app.listen_to_tests();
    }
    app.prepare();
    APP.set(Some(app));
    drain();
    window::run();
    // Everything is closed before the message is shown, so another start does not wait for it.
    let app = APP.take();
    #[cfg(windows)]
    let update = app.as_ref().and_then(App::version_to_install);
    let restarts = app.as_ref().is_some_and(|app| app.updates.restarts);
    if let Some(failure) = app.and_then(|app| Some(app.failure?.text(app.settings.language))) {
        return Err(failure);
    }
    let mut addresses = instance::take_incoming();
    if restarts && addresses.is_empty() {
        addresses.push(String::new());
    }
    Ok(Ended {
        addresses,
        #[cfg(windows)]
        update,
    })
}

/// Keeps the styles that were chosen at the installation, and leaves the other settings as they are.
pub fn keep_styles(options: &StartOptions) -> io::Result<()> {
    let folder = options.data_folder().ok_or(io::ErrorKind::NotFound)?;
    fs::create_dir_all(&folder)?;
    let path = folder.join(SETTINGS);
    let mut settings =
        Settings::load(&path).map_err(|error| io::Error::other(error.to_string()))?;
    settings.styles = options.chosen_styles.iter().copied().collect();
    if let Some(&first) = options.chosen_styles.first() {
        settings.show_in(first);
    }
    settings.save(&path)
}

impl StartOptions {
    fn data_folder(&self) -> Option<PathBuf> {
        let folder = || Some(shell::local_data_folder()?.join("Brume"));
        self.data_dir.clone().or_else(folder)
    }

    /// The command line wins over the settings, which only ask for it in the simple style.
    fn draws_bars(&self, settings: &Settings) -> bool {
        let is_chosen = settings.fast_bars && settings.style == Style::Simple;
        // The demonstration says what it is in the page of the interface.
        !self.is_demo && (self.is_native || (is_chosen && !self.is_web))
    }
}

impl App {
    fn open_first_tab(&mut self) {
        if self.options.is_demo {
            return self.open_demo();
        }
        let address =
            self.options.address.as_deref().and_then(|address| {
                super::address::resolve(address, self.settings.search_address())
            });
        let id = self.tabs.add(Kind::NewTab, None).id;
        self.tabs.select(id);
        if let Some(url) = address {
            self.open(id, &url);
        }
    }

    /// Erases what the last session left, then starts the engine. The interface does not wait for the
    /// blocker, which is built meanwhile, but the pages do.
    fn prepare(&mut self) {
        self.engine.is_preparing = true;
        let engine = self.paths.engine.clone();
        let blocker = self.blocker.folder().clone();
        let kept = self.settings.sites_to_keep();
        let extensions = self.settings.extensions_to_keep();
        #[cfg(not(windows))]
        let cookies = self.paths.cookies.clone();
        let (remote, blocker_remote) = (self.queue.remote(), self.queue.remote());
        thread::spawn(move || {
            let prepared = panic::catch_unwind(|| blocker::prepare(&blocker));
            mark("the rules are written");
            blocker_remote.run(move |app| app.rules_written(prepared.ok().and_then(Result::ok)));
        });
        thread::spawn(move || {
            // The engine waits until nothing is left: a second sudden stop then finds one session to erase, not two.
            let cleaned = site_data::prune(&engine, &kept, &extensions, PAGE_PROFILE);
            mark("the last session is erased");
            #[cfg(not(windows))]
            let cookies = super::kept_cookies::read(&cookies);
            let fatal = |app: &App, error: std::io::Error| {
                Fatal::LastSession(app.paths.engine.clone(), error.to_string())
            };
            remote.run(move |app| {
                app.engine.is_preparing = false;
                #[cfg(not(windows))]
                app.cookies_are_read(cookies);
                if app.engine.phase == Phase::Leaving {
                    // Not before everything is erased.
                    return app.erase_and_quit();
                }
                if let Err(error) = cleaned {
                    // Leaving would only try to erase it once more.
                    app.failure = Some(fatal(app, error));
                    app.window.hide();
                    return app.window.quit();
                }
                app.start_engine();
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_only_ask_for_the_fast_bars_in_the_simple_style() {
        let draws = |style, fast_bars, is_native, is_web| {
            let settings = Settings {
                style,
                fast_bars,
                ..Default::default()
            };
            let options = StartOptions {
                is_native,
                is_web,
                ..Default::default()
            };
            options.draws_bars(&settings)
        };
        assert!(draws(Style::Simple, true, false, false));
        assert!(!draws(Style::Simple, false, false, false));
        assert!(!draws(Style::Simple, true, false, true));
        assert!(!draws(Style::Cells, true, false, false));
        assert!(draws(Style::Cells, true, true, false));
        assert!(draws(Style::Cells, false, true, false));
        let demo = StartOptions {
            is_native: true,
            is_demo: true,
            ..Default::default()
        };
        assert!(!demo.draws_bars(&Settings::default()));
    }
}
