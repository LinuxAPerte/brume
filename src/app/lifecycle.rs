//! Life of the engine: starting it, stopping it, and starting it again.

use std::{cell::Cell, mem, rc::Rc, time::Instant};

use super::{
    App,
    blocking::{FILTER_TIMER, LINK_TIMER},
    crashes::Crashes,
    demo,
    fatal::Fatal,
    policy::{Client, Source},
    queue::Event,
    tab::Kind,
};

use crate::{
    engine::{
        Failure,
        environment::{Environment, Options, Proxy},
        view::{ColorScheme, Role, View},
    },
    network::proxy::ProxyState,
    platform::{self, process, shell},
    storage::settings::{Language, Style, Theme},
    timeline::mark,
    ui,
};

/// Time left to the engine to stop by itself.
const STOP_TIMER: usize = 1;
const STOP_TIMEOUT: u32 = 8000;
/// The same when there is nothing to finish writing: no page was open, or everything is erased just
/// after.
const SHORT_STOP_TIMEOUT: u32 = 2000;
/// Time left to the engine to answer when it is stopped during its start, which is slow just after
/// the start of Windows. Other starts of the browser wait a little longer than that.
const ANSWER_TIMEOUT: u32 = 15_000;
pub(super) const PROXY_TIMER: usize = 2;
const PROXY_INTERVAL: u32 = 10_000;

/// Background of the window before the interface is painted, in the light and in the dark. Must match `--mist` in
/// `ui/css/theme.css` and in `ui/css/simple/theme.css`.
const CELLS: [(u8, u8, u8); 2] = [(0xdc, 0xe4, 0xf7), (0x10, 0x15, 0x2e)];
const SIMPLE: [(u8, u8, u8); 2] = [(0xf3, 0xf4, 0xf7), (0x1b, 0x1c, 0x20)];

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) enum Phase {
    #[default]
    Starting,
    Running,
    /// Waiting for the engine process to end, then starting it again.
    Restarting,
    /// Waiting for the engine process to end, then erasing the data.
    Leaving,
}

#[derive(Default)]
pub struct Engine {
    pub(super) phase: Phase,
    /// It stops once the last pages have nothing left to say.
    pub(super) is_parting: bool,
    /// The thread that prepares the start still uses the folder of the engine.
    pub(super) is_preparing: bool,
    /// The engine has not answered yet to a step of its start. Stopping waits for it: the engine
    /// would otherwise start after the browser has left.
    is_awaited: bool,
    environment: Option<Environment>,
    process: Option<u32>,
    pub(super) crashes: Crashes,
    /// Views that this engine was asked for, until it answers.
    creations: Rc<Cell<u32>>,
    /// Its process ended before it answered about all of them.
    is_gone: bool,
}

/// A view that was asked for. Dropped with the answer.
pub(super) struct Creation(Rc<Cell<u32>>);

impl Drop for Creation {
    fn drop(&mut self) {
        self.0.set(self.0.get() - 1);
    }
}

impl Engine {
    /// Where views are created. A new view would keep alive an engine that must stop.
    pub fn environment(&self) -> Option<&Environment> {
        self.environment.as_ref().filter(|_| self.is_ready())
    }

    pub(super) fn end_process(&self) {
        self.process.into_iter().for_each(process::terminate);
    }

    pub fn is_ready(&self) -> bool {
        self.phase == Phase::Running
    }

    /// Must be called for each view that is created, then `App::creation_ended` once it is.
    pub(super) fn begin_creation(&self) -> Creation {
        self.creations.set(self.creations.get() + 1);
        Creation(self.creations.clone())
    }

    pub fn version(&self) -> String {
        self.environment
            .as_ref()
            .map(Environment::version)
            .unwrap_or_default()
    }
}

impl App {
    pub(super) fn start_engine(&mut self) {
        self.end_bubbles();
        let options = Options {
            folder: self.paths.engine.clone(),
            proxy: if self.options.is_demo {
                Some(demo::dead_end())
            } else {
                self.settings.mullvad.then(|| Proxy {
                    host: self.settings.proxy_host.clone(),
                    port: self.settings.proxy_port,
                })
            },
            language: match self.settings.language {
                Language::System => None,
                Language::English => Some("en-US".into()),
                Language::French => Some("fr-FR".into()),
            },
            debugging_port: self.options.debugging_port,
            more: self.options.engine_options.clone(),
        };
        let (exited, created) = (self.queue.clone(), self.queue.clone());
        let started = Environment::create(
            &options,
            move || exited.push(Event::EngineExited),
            move |environment| created.then(move |app| app.engine_started(environment)),
        );
        self.engine.is_awaited = started.is_ok();
        if let Err(error) = started {
            self.fail(Fatal::Engine(error.message()));
        }
    }

    fn engine_started(&mut self, environment: platform::Result<Environment>) {
        if !self.engine.is_awaited {
            // Too late: the browser is already leaving without the engine.
            return;
        }
        self.engine.is_awaited = false;
        if self.engine.phase == Phase::Leaving {
            // The engine has no process before its first view.
            return self.go_on_without_engine();
        }
        match environment {
            Ok(environment) => self.engine.environment = Some(environment),
            Err(error) => {
                return self.fail(Fatal::Engine(error.message()));
            }
        }
        mark("the engine answers");
        self.engine.phase = Phase::Running;
        if self.settings.mullvad {
            self.window.set_timer(PROXY_TIMER, PROXY_INTERVAL);
            self.check_proxy();
        } else {
            self.window.stop_timer(PROXY_TIMER);
            self.proxy = ProxyState::Off;
        }
        if self.native.is_none() {
            self.create_interface();
        } else {
            self.tell_what_was_lost();
        }
        self.start_blocker();
        // Its view is made meanwhile.
        if let Some(id) = self.tabs.active_id() {
            self.wake_tab(id);
        }
        self.start_sleep_timer();
    }

    pub(super) fn create_interface(&mut self) {
        // The bars that Brume draws are always there: this page only comes above them.
        if self.native.is_none() {
            self.forget_bars();
        }
        let Some(environment) = self.engine.environment() else {
            return;
        };
        let (queue, icons) = (self.queue.clone(), self.icons.clone());
        let client = Rc::new(Client {
            source: Source::Interface,
            policy: self.policy.clone(),
            queue: self.queue.clone(),
            wire: None,
        });
        let role = Role::Interface(Box::new(move |path| ui::content(path, &icons)));
        let creation = self.engine.begin_creation();
        let created = move |view: platform::Result<View>| {
            queue.then(move |app| {
                app.creation_ended(creation, &view);
                if app.engine.phase == Phase::Starting {
                    // The engine that was asked is gone, and the next one is on its way.
                    return;
                }
                mark("the view of the interface is created");
                app.engine.is_awaited = false;
                if let Ok(view) = &view {
                    app.engine.process = view.engine_process();
                }
                if !app.engine.is_ready() {
                    // The view is dropped, and the engine stops with the last one.
                    return app.wait_for_exit();
                }
                let opened = view.and_then(|view| {
                    view.navigate(&ui::address(app.options.is_demo))?;
                    app.interface = Some(view);
                    Ok(())
                });
                match opened {
                    Ok(()) => {
                        app.apply_theme();
                        app.size_interface();
                    }
                    // Also what happens when the engine stops during its start.
                    Err(error) => app.restart_or_fail(Fatal::Interface(error.message())),
                }
            });
        };
        let started = self.window.create_view_host(true).and_then(|host| {
            View::create(environment, host, role, self.options.scale, client, created)
        });
        self.engine.is_awaited = started.is_ok();
        if let Err(error) = started {
            self.fail(Fatal::Interface(error.message()));
        }
    }

    /// The process of the engine starts with its first view, which is not the interface when Brume draws its bars
    /// itself. Must be called after any other view was asked for.
    pub(super) fn await_first_view(&mut self) {
        if self.native.is_some() && self.engine.process.is_none() {
            self.engine.is_awaited = true;
        }
    }

    /// Must be called first of all with the views of `await_first_view`.
    pub(super) fn engine_answered(&mut self, view: &platform::Result<View>) {
        // While it is starting, the engine that was asked is gone, and the next one is on its way.
        if self.native.is_none() || self.engine.phase == Phase::Starting {
            return;
        }
        if self.engine.process.is_none() {
            self.engine.process = view.as_ref().ok().and_then(View::engine_process);
        }
        if mem::take(&mut self.engine.is_awaited) && !self.engine.is_ready() {
            // The view is dropped, and the engine stops with the last one.
            self.wait_for_exit();
        }
    }

    /// The interface is loaded, and receives the state.
    pub(super) fn listen_to_interface(&mut self) {
        self.outbox.ready = true;
        mark("the interface is ready");
        self.count_again();
        if let Some(interface) = &self.interface {
            interface.set_visible(true);
        }
        self.show_active_page();
        self.publish();
        if self.native.is_some() {
            return self.helper_ready();
        }
        if let Some(wanted) = self.layout.wanted.take() {
            self.send(&wanted);
            self.give_letters();
            if let Some(interface) = &self.interface {
                interface.focus();
            }
        } else {
            self.focus_view();
            if (self.tabs.active()).is_some_and(|tab| tab.kind == Kind::NewTab) {
                self.focus_address();
            }
        }
        self.tell_what_was_lost();
    }

    /// The interface has just come: it can show a message.
    fn tell_what_was_lost(&mut self) {
        // The message about a refused file was lost if the change stopped the previous interface.
        self.save_again();
        if mem::take(&mut self.bookmarks.was_damaged) {
            self.toast("bookmarks-damaged");
        }
    }

    pub(super) fn interface_failed(&mut self, failure: Failure) {
        match failure {
            Failure::Engine => self.engine_failed(),
            Failure::Page => {
                self.interface = None;
                self.outbox.reset();
                self.layout.overlay = false;
                if let Some(native) = &mut self.native {
                    // Opened again if it is still needed.
                    return native.helper.reset();
                }
                self.create_interface();
            }
            Failure::Unresponsive => {}
        }
    }

    pub(super) fn apply_theme(&mut self) {
        let (scheme, dark) = match self.settings.theme {
            Theme::System => (ColorScheme::System, shell::prefers_dark()),
            Theme::Light => (ColorScheme::Light, false),
            Theme::Dark => (ColorScheme::Dark, true),
        };
        let backgrounds = match self.settings.style {
            Style::Simple => SIMPLE,
            Style::Cells => CELLS,
        };
        self.window
            .set_background(backgrounds[usize::from(dark)], dark);
        if let Some(native) = &self.native {
            let is_still = shell::prefers_stillness();
            native.bars.set_look(self.theme_of_bars(), is_still);
        }
        // One view of each profile is enough.
        let page = self.tabs.iter().find_map(|tab| tab.view.as_ref());
        for view in page.into_iter().chain(&self.interface) {
            view.set_color_scheme(scheme);
        }
        for tab in self.tabs.iter_mut() {
            tab.work.theme_changed();
        }
    }

    /// The engine process stopped by itself.
    pub(super) fn engine_failed(&mut self) {
        if self.engine.phase == Phase::Running {
            self.restart_or_fail(Fatal::EngineKeepsStopping);
        }
    }

    /// Starts the engine again, or gives up for this reason when it happened too often.
    fn restart_or_fail(&mut self, reason: Fatal) {
        if self.engine.crashes.may_restart(Instant::now()) {
            self.stop_engine(Phase::Restarting);
        } else {
            self.fail(reason);
        }
    }

    /// The engine stops now that its last views are closed.
    pub(super) fn release_engine(&mut self) {
        self.drop_views();
        if self.engine.is_preparing {
            // The end of the preparation sees the new phase.
            return;
        }
        if self.engine.environment.is_none() && !self.engine.is_awaited {
            return self.go_on_without_engine();
        }
        self.wait_for_exit();
    }

    /// What is not a page. The pages are gone already.
    fn drop_views(&mut self) {
        self.downloads.clear();
        self.blocker.stop();
        self.forget_requests();
        self.interface = None;
        if let Some(native) = &mut self.native {
            native.helper.reset();
        }
    }

    fn wait_for_exit(&self) {
        let is_all_erased =
            self.engine.phase == Phase::Leaving && self.settings.sites_to_keep().is_empty();
        // Its process is gone: nothing is left to write, and only an answer about a view is still awaited.
        let is_over = self.engine.is_gone && self.engine.phase == Phase::Restarting;
        let is_unused = self.engine.process.is_none() || is_over;
        let timeout = if self.engine.is_awaited {
            ANSWER_TIMEOUT
        } else if is_all_erased || is_unused {
            SHORT_STOP_TIMEOUT
        } else {
            STOP_TIMEOUT
        };
        self.window.set_timer(STOP_TIMER, timeout);
    }

    /// The engine process ended, by itself or not.
    pub(super) fn engine_exited(&mut self) {
        mark("the engine has ended");
        if self.engine.environment.is_none() {
            // The end of this process has already been handled.
            return;
        }
        if self.engine.creations.get() > 0 {
            // A view asked for at this moment can start the engine again: nothing is erased, and no other engine
            // starts, before it has answered.
            self.engine.is_gone = true;
            return self.engine_failed();
        }
        self.engine.environment = None;
        self.go_on_without_engine();
    }

    /// The engine has answered about a view, which is not used yet.
    pub(super) fn creation_ended(&mut self, creation: Creation, view: &platform::Result<View>) {
        let is_former = !Rc::ptr_eq(&creation.0, &self.engine.creations);
        drop(creation);
        if is_former || !self.engine.is_gone {
            return;
        }
        if let Some(process) = view.as_ref().ok().and_then(View::engine_process) {
            // Started again for this view. It stops with it, and says so.
            self.engine.process = Some(process);
            self.engine.is_gone = false;
        } else if self.engine.creations.get() == 0 {
            self.engine_exited();
        }
    }

    fn go_on_without_engine(&mut self) {
        self.window.stop_timer(STOP_TIMER);
        if self.engine.is_parting {
            // It ended while the last pages were still heard.
            self.end_goodbyes();
            self.leave_pages(self.engine.phase);
            self.drop_views();
        }
        self.engine.is_awaited = false;
        self.engine.is_gone = false;
        self.engine.creations = Rc::default();
        self.engine.process = None;
        self.empty_quarantine();
        self.end_import(Vec::new());
        match self.engine.phase {
            Phase::Starting => {}
            Phase::Running => self.engine_failed(),
            Phase::Restarting => {
                self.engine.phase = Phase::Starting;
                self.start_engine();
            }
            Phase::Leaving => self.erase_and_quit(),
        }
    }

    pub(super) fn timer(&mut self, id: usize) {
        match id {
            STOP_TIMER => {
                mark("the engine did not stop in time");
                self.window.stop_timer(STOP_TIMER);
                self.engine.end_process();
                if self.engine.phase == Phase::Leaving && self.engine.is_awaited {
                    // The engine never answered.
                    self.engine.environment = None;
                    return self.go_on_without_engine();
                }
                // Those that are not there yet will not come.
                self.engine.creations = Rc::default();
                self.engine_exited();
            }
            PROXY_TIMER => self.check_proxy(),
            super::file_checks::HELD_TIMER => self.look_for_held_files(),
            super::helper::HELPER_TIMER => self.close_helper(),
            super::handover::HANDOVER_TIMER => self.end_handover(),
            super::sealing::LOOK_TIMER => self.end_looks(),
            super::exit::GOODBYE_TIMER => self.wait_for_goodbyes(),
            FILTER_TIMER => {
                self.update_filters_if_due();
                self.look_for_version_if_due();
            }
            LINK_TIMER => {
                self.window.stop_timer(LINK_TIMER);
                self.blocker.look_again();
            }
            super::sleeping::SLEEP_TIMER => self.let_tabs_sleep(),
            super::early::EARLY_TIMER => self.forget_early_views(),
            super::veil::VEIL_TIMER => self.lift_veil(),
            super::graphics::COVER_TIMER => self.uncover(),
            super::picture::RETURN_TIMER => self.show_drawn_page(),
            _ => self.tab_timer(id),
        }
    }
}
