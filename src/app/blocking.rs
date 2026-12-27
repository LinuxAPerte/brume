//! Links the internal extension with the tabs and the settings.

use std::{rc::Rc, thread, time::Instant};

use url::Url;

use super::{
    App,
    opening::Problem,
    policy::{Client, Source},
    tab::{Tab, TabId},
};
use crate::{
    engine::{
        Failure, ViewEvent,
        view::{Role, View},
    },
    platform,
    privacy::{
        blocker::{self, Blocked, Message, Prepared},
        site::site_of,
    },
    timeline::mark,
};

pub(super) const FILTER_TIMER: usize = 3;
/// How often the age of the lists is checked while the browser stays open.
const FILTER_INTERVAL: u32 = 3_600_000;
pub(super) const LINK_TIMER: usize = 6;
const LINK_INTERVAL: u32 = 50;

impl App {
    /// The files of the blocker are up to date, or the ones of the last session stay.
    pub(super) fn rules_written(&mut self, prepared: Option<Prepared>) {
        if let Some(prepared) = prepared {
            self.blocker.install(prepared);
        }
        self.blocker.has_files = true;
        self.start_blocker();
    }

    /// Creates the hidden page of the extension, as soon as both the files and the engine are ready.
    pub(super) fn start_blocker(&mut self) {
        if !self.blocker.has_files {
            return;
        }
        let Some(environment) = self.engine.environment() else {
            return;
        };
        let queue = self.queue.clone();
        let client = Rc::new(Client {
            source: Source::Blocker,
            policy: self.policy.clone(),
            queue: self.queue.clone(),
            wire: None,
        });
        let creation = self.engine.begin_creation();
        let created = move |view: platform::Result<View>| {
            queue.then(move |app| {
                app.creation_ended(creation, &view);
                app.engine_answered(&view);
                match view {
                    // Too late: the view is dropped, so that the engine can stop.
                    _ if !app.engine.is_ready() => {}
                    Ok(view) => {
                        mark("the view of the blocker is created");
                        app.blocker.start(view);
                        app.load_extension();
                    }
                    Err(_) => app.blocker_failed(),
                }
            });
        };
        let started = self
            .window
            .create_view_host(false)
            .and_then(|host| View::create(environment, host, Role::Blocker, None, client, created));
        if started.is_err() {
            return self.blocker_failed();
        }
        self.await_first_view();
    }

    /// Loads the extension, or loads it again after its rules changed.
    fn load_extension(&mut self) {
        self.blocker.begin_reload();
        self.hold_requests();
        let folder = blocker::extension_folder(self.blocker.folder());
        let queue = self.queue.clone();
        let loaded = self.blocker.control().map(|control| {
            control.add_extension(&folder, move |id| {
                queue.then(move |app| {
                    mark("the extension is loaded");
                    let opened = id.and_then(|id| {
                        let control = app.blocker.control().ok_or(platform::Error::empty())?;
                        control.navigate(&format!("chrome-extension://{id}/control.html"))
                    });
                    if opened.is_err() {
                        app.blocker_failed();
                    }
                });
            })
        });
        if !matches!(loaded, Some(Ok(()))) {
            self.blocker_failed();
        }
    }

    fn blocker_failed(&mut self) {
        self.blocker.set_failed();
        self.forget_requests();
        self.updates.give_up();
        self.toast("blocker-failed");
        self.wake_waiting_tabs();
        self.open_configured_pages();
    }

    pub(super) fn configure_blocker(&self) {
        self.blocker
            .configure(&self.settings, &self.policy.https.borrow());
    }

    /// Applies a new exception of the user, then opens the page that needs it.
    pub(super) fn open_after_configuration(&mut self, id: TabId, url: Url) {
        if self.blocker.has_failed() {
            return self.open(id, &url);
        }
        self.after_configuration.push((id, Some(url)));
        self.configure_blocker();
    }

    fn configuration_ended(&mut self) {
        self.blocker.end_change();
        if !self.blocker.is_configuring() {
            self.open_configured_pages();
        }
    }

    fn open_configured_pages(&mut self) {
        for (tab, url) in std::mem::take(&mut self.after_configuration) {
            match url {
                Some(url) => self.open(tab, &url),
                None => self.reload_tab(tab),
            }
        }
    }

    /// Nothing is downloaded while the blocker is off.
    pub(super) fn update_filters_if_due(&mut self) {
        if self.settings.blocker && !self.options.is_demo {
            self.blocker.update_if_due();
        }
    }

    pub(super) fn blocker_event(&mut self, event: ViewEvent) {
        match event {
            ViewEvent::Message(json) => match serde_json::from_str(&json) {
                Ok(message) => self.blocker_message(message),
                // Without the message, which can hold what the user types.
                Err(error) => debug_assert!(false, "{:?}", error.classify()),
            },
            // The rules are still there, but nothing can change them any more.
            ViewEvent::Failed(Failure::Page) if self.blocker.is_ready() => self.load_extension(),
            ViewEvent::Failed(Failure::Page) => self.blocker_failed(),
            _ => {}
        }
    }

    fn blocker_message(&mut self, message: Message) {
        match message {
            Message::Ready => {
                mark("the page of the extension is ready");
                // After an update, the extension starts again with the new rules.
                if self.blocker.is_ready() {
                    self.blocker.end_update();
                }
                self.blocker.forget_changes();
                self.hold_requests();
                self.configure_blocker();
            }
            Message::Configured => {
                if !self.blocker.is_ready() {
                    mark("the blocker is ready");
                    self.blocker.set_ready();
                    self.wake_waiting_tabs();
                    self.window.set_timer(FILTER_TIMER, FILTER_INTERVAL);
                    self.update_filters_if_due();
                    self.look_for_version_if_due();
                }
                self.configuration_ended();
                self.send_held_requests();
                self.resume_update();
            }
            Message::Tabs { ids } => {
                if !self.link_tabs(ids) {
                    return self.window.set_timer(LINK_TIMER, LINK_INTERVAL);
                }
                for request in self.blocker.take_waiting() {
                    self.count_blocked(&request);
                }
                for (tab, frame) in self.blocker.take_typed() {
                    self.frame_typed(tab, frame);
                }
                for (tab, frame, is_written) in self.blocker.take_worked() {
                    self.note_work(tab, frame, is_written);
                }
            }
            Message::List { name, text } => self.blocker.receive(name, text),
            Message::Updated { failed } => self.install_lists(failed),
            Message::Blocked { requests } => {
                for request in requests {
                    if self.tab_of(request.tab).is_some() {
                        self.count_blocked(&request);
                    } else {
                        self.blocker.wait_for_tab(request);
                    }
                }
            }
            Message::Elements {
                tab,
                frame,
                address,
                classes,
                ids,
                is_new,
            } => {
                if is_new && self.tab_of(tab).is_some_and(|tab| tab.lists_in_page) {
                    self.blocker.draw_lists(tab, Some(frame), true);
                }
                if self.tab_of(tab).is_some_and(|tab| self.protects(tab)) {
                    self.blocker.hide(tab, frame, &address, &classes, &ids);
                }
            }
            Message::Seen(seen) => {
                self.note_drawing(&seen);
                self.page_seen(seen);
            }
            Message::Typed { tab, frame } if self.tab_of(tab).is_none() => {
                self.blocker.keep_typed(tab, frame);
            }
            Message::Typed { tab, frame } => self.frame_typed(tab, frame),
            Message::Worked {
                tab,
                frame,
                is_written,
            } => self.note_work(tab, frame, is_written),
            Message::Sent { tab, frame, at } => self.frame_sent(tab, frame, at),
            Message::Link(link) => self.follow_link(link),
            Message::Fields { id, tab, frames } => self.fields_read(id, tab, frames),
            Message::Answer { id, status, text } => self.analysis_answered(id, status, &text),
            Message::Fetched(answer) => self.version_answered(answer),
            Message::Error { op, text } => {
                debug_assert!(false, "blocker: {op}: {text}");
                if !self.blocker.is_ready() {
                    self.blocker_failed();
                }
                if op == "configure" {
                    self.configuration_ended();
                }
            }
        }
    }

    /// The extension numbers the tabs in its own way. New numbers grow with the order of creation,
    /// which is also the order in which our views are created. Returns false when the tabs must be asked
    /// for again: a view that was just closed can still be listed, and would give its number to another.
    fn link_tabs(&mut self, mut ids: Vec<i64>) -> bool {
        // A window that a page opens gets a number, then another one once it is shown.
        for tab in self.downloads.parked.iter_mut().chain(self.tabs.iter_mut()) {
            tab.extension_id = tab.extension_id.filter(|id| ids.contains(id));
        }
        ids.retain(|&id| self.tab_of(id).is_none());
        ids.sort_unstable();
        // The extension still sees the views kept for a download.
        let mut unknown: Vec<_> = self
            .downloads
            .parked
            .iter_mut()
            .chain(self.tabs.iter_mut())
            .filter(|tab| tab.any_view().is_some() && tab.extension_id.is_none())
            .collect();
        if unknown.len() != ids.len() && self.blocker.may_look_again() {
            return false;
        }
        unknown.sort_by_key(|tab| tab.view_order);
        // From the newest, which is still there.
        for (tab, id) in unknown.into_iter().rev().zip(ids.into_iter().rev()) {
            tab.extension_id = Some(id);
            if tab.lists_in_page {
                self.blocker.draw_lists(id, None, true);
            }
        }
        true
    }

    pub(super) fn tab_of(&self, extension_id: i64) -> Option<&Tab> {
        self.tabs
            .iter()
            .chain(&self.downloads.parked)
            .find(|tab| tab.extension_id == Some(extension_id))
    }

    fn note_work(&mut self, number: i64, frame: i64, is_written: bool) {
        let known = |tab: &&mut Tab| tab.extension_id == Some(number);
        match self.tabs.iter_mut().find(known) {
            Some(tab) => tab.work.note(&tab.url, is_written, frame != 0),
            None => self.blocker.keep_worked(number, frame, is_written),
        }
    }

    pub(super) fn protects(&self, tab: &Tab) -> bool {
        self.settings.blocker && !self.leaves_alone(tab)
    }

    /// What is typed in this tab stays in its page. The switch of the blocker does not change it, but the one of a site does.
    pub(super) fn holds_typed(&self, tab: &Tab) -> bool {
        self.settings.hold_typed && !self.leaves_alone(tab)
    }

    /// The user asked to leave the site of this tab alone.
    fn leaves_alone(&self, tab: &Tab) -> bool {
        let next = tab.target.as_ref().map_or(&tab.url, |target| &target.url);
        let site = Url::parse(next).ok().and_then(|url| site_of(&url));
        site.is_some_and(|site| self.settings.unblocked_sites.contains(&site))
    }

    fn count_blocked(&mut self, request: &Blocked) {
        if !self.blocker.is_blocking(request.rule) {
            return;
        }
        let host = Url::parse(&request.address)
            .ok()
            .and_then(|url| Some(url.host_str()?.to_owned()));
        let tab = self
            .tabs
            .iter_mut()
            .find(|tab| tab.extension_id == Some(request.tab));
        let (Some(tab), Some(host)) = (tab, host) else {
            return;
        };
        if request.page {
            // The page went there by itself, and may have written in this address what the user typed.
            if tab.is_cut() {
                return;
            }
            tab.loading = false;
            tab.stopped = Some((request.address.clone(), Instant::now()));
            tab.url.clone_from(&request.address);
            tab.problem = Some(Problem::Blocked {
                address: request.address.clone(),
            });
            self.show_active_page();
        } else {
            tab.count_blocked(host);
        }
    }

    /// Opens a page that the lists block, and lets its site through until the browser is closed.
    pub(super) fn open_blocked_page(&mut self) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let Some(Problem::Blocked { address }) = &tab.problem else {
            return;
        };
        let (id, Ok(url)) = (tab.id, Url::parse(address)) else {
            return;
        };
        self.blocker.open_anyway(site_of(&url).unwrap_or_default());
        self.open_after_configuration(id, url);
    }

    fn install_lists(&mut self, failed: usize) {
        let Some(received) = self.blocker.end_download(failed) else {
            return;
        };
        let folder = self.blocker.folder().clone();
        let remote = self.queue.remote();
        thread::spawn(move || {
            let prepared = blocker::install_lists(&folder, received);
            remote.run(move |app| app.lists_installed(prepared));
        });
    }

    fn lists_installed(&mut self, prepared: std::io::Result<Prepared>) {
        match prepared {
            Ok(prepared) => {
                self.blocker.install(prepared);
                self.load_extension();
            }
            Err(_) => {
                self.blocker.end_update();
                self.toast("save-failed");
            }
        }
    }
}
