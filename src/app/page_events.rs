//! What happens inside the pages.

use std::{thread, time::Duration};

use url::Url;

use super::{
    App,
    opening::{Problem, Target},
    tab::TabId,
};
use crate::{
    engine::{Failure, LoadError, ViewEvent, shares::is_share, view::View},
    timeline::mark,
};

/// The end of a navigation stopped by the lists follows at once.
const STOPPED_DELAY: Duration = Duration::from_secs(5);
/// Same for a navigation of the engine that takes the place of another one.
const REOPEN_DELAY: Duration = Duration::from_millis(500);

/// Time left to the extension to say that it stopped a page that failed without a known reason. The
/// engine tries such a page again after a second.
const REASON_DELAY: Duration = Duration::from_millis(500);

impl App {
    pub(super) fn page_event(&mut self, id: TabId, event: ViewEvent) {
        #[cfg(windows)]
        let event = match event {
            ViewEvent::NewWindow(request) if self.is_from_an_extension(&request) => {
                return self.extension_opens(request);
            }
            event => event,
        };
        let is_active = self.tabs.active_id() == Some(id);
        let Some(tab) = self.tabs.get_mut(id) else {
            return self.parked_page_event(id, event);
        };
        if tab.view.is_none() && tab.early.view().is_some() {
            // Nothing is open in it yet: only its end matters.
            return match event {
                #[cfg(windows)]
                ViewEvent::Failed(Failure::Engine) if self.extensions.are_loaded() => {
                    self.view_ended(Some(id));
                }
                ViewEvent::Failed(Failure::Engine) => self.engine_failed(),
                ViewEvent::Failed(Failure::Page) => {
                    tab.lose_early_view();
                    self.wake_tab(id);
                }
                _ => {}
            };
        }
        match event {
            ViewEvent::NavigationStarted(navigation) => {
                // After a declined password, the engine opens the page again by itself.
                let missed = tab
                    .missed
                    .take()
                    .filter(|(_, time)| !navigation.by_user && time.elapsed() < REOPEN_DELAY);
                if let Some((url, _)) = missed {
                    return self.load(id, Target::chosen(url));
                }
                if tab.is_late(&navigation) {
                    return;
                }
                tab.work.navigation_started(&navigation);
                let by_user = tab.start(&navigation);
                self.graphics.page_arrives();
                self.questions.leave_page(id);
                if by_user {
                    self.questions.sign_ins.forget(id);
                }
            }
            ViewEvent::CertificateRefused(address) => tab.refuse_certificate(&address),
            ViewEvent::ContentLoading {
                id: navigation,
                is_error: true,
            } => {
                tab.show_engine_message();
                // The message of a navigation can arrive after the start of the next one.
                if navigation == tab.navigation {
                    tab.failed = true;
                }
                self.end_page(id);
            }
            ViewEvent::ContentLoading {
                id: navigation,
                is_error: false,
            } => {
                mark("a page arrives");
                tab.replace_page();
                tab.work.page_arrived(navigation);
                tab.sleep.forget_looks();
                tab.painted = true;
                tab.problem = None;
                if navigation == tab.navigation {
                    tab.target = None;
                }
                if let Some(url) = tab.view.as_ref().and_then(View::url) {
                    tab.follow(url);
                }
                self.end_page(id);
                self.find_place_again(id);
                if is_active {
                    self.show_active_page();
                    self.focus_arrived_page();
                }
            }
            ViewEvent::NavigationCompleted {
                id: navigation,
                error,
            } => {
                mark("a page is loaded");
                if navigation == tab.navigation && !self.waits_for_sign_in(id, error) {
                    self.navigation_completed(id, error);
                }
            }
            // The engine only moved inside the page, which it does not call a navigation.
            ViewEvent::UrlChanged(url) if tab.is_waiting_for(&url) => {
                self.policy.forget(id);
                self.end_without_page(id);
                if is_active {
                    self.focus_arrived_page();
                }
            }
            ViewEvent::UrlChanged(url) => tab.address_changed(url),
            ViewEvent::HistoryChanged { back, forward } => tab.history_changed(back, forward),
            ViewEvent::TitleChanged(title) => {
                if tab.sleep.hidden_since.is_some() && !tab.loading && title != tab.title {
                    tab.work.title_changed();
                    tab.has_news = tab.pin.is_some();
                }
                tab.title = title;
            }
            ViewEvent::IconChanged(icon) => {
                tab.icon = self.icons.set(id, icon);
                // Some sites have an icon for the day and another one for the night.
                if tab.work.takes_icon() && self.bookmarks.find(&tab.url).is_some() {
                    self.icons.keep(id, &tab.url);
                }
            }
            ViewEvent::AudioChanged { playing, muted } => {
                tab.playing = playing;
                tab.muted = muted;
            }
            ViewEvent::ScreenShared => tab.is_capturing = true,
            ViewEvent::ZoomChanged(zoom) => tab.zoom = zoom,
            ViewEvent::FullscreenChanged(fullscreen) => {
                // The page would hide the field where the user types, and receive the rest. The shortcut of the address
                // bar is enough for the engine to let it try.
                let has_keyboard =
                    |view: &Option<View>| view.as_ref().is_some_and(View::has_keyboard);
                let is_typed = has_keyboard(&self.interface)
                    || (self.layout.is_typing && !has_keyboard(&tab.view));
                if fullscreen && is_active && (is_typed || self.layout.overlay) {
                    if let Some(view) = &tab.view {
                        view.exit_fullscreen();
                    }
                } else if is_active && self.layout.page_fullscreen != fullscreen {
                    self.layout.page_fullscreen = fullscreen;
                    self.apply_fullscreen();
                }
            }
            ViewEvent::FindChanged { current, total } => {
                if is_active {
                    self.outbox.found = Some((current, total));
                }
            }
            ViewEvent::NewWindow(request) => {
                if request.user_initiated {
                    let background = request.background;
                    self.open_window(id, request, background);
                } else {
                    tab.blocked_window = Some(request.url.clone());
                }
            }
            ViewEvent::Permission(request) => self.ask_permission(id, request),
            ViewEvent::Dialog(dialog) => self.open_dialog(id, dialog),
            ViewEvent::SignIn(request) => self.ask_to_sign_in(id, request),
            ViewEvent::OutsideLink(link) => self.ask_to_open(id, link),
            ViewEvent::ContextMenu(request) => {
                if is_active {
                    self.open_menu(request, true);
                }
            }
            ViewEvent::Outgoing(request) => self.check_outgoing(id, request),
            ViewEvent::Download(request) => self.start_download(id, request),
            ViewEvent::FileCheck(check) => self.check_file(check),
            ViewEvent::CloseRequested => self.page_left(id),
            ViewEvent::Failed(Failure::Page) => {
                tab.loading = false;
                tab.painted = false;
                tab.problem = Some(Problem::Crashed);
                self.end_page(id);
                self.show_active_page();
            }
            #[cfg(windows)]
            ViewEvent::Failed(Failure::Engine) if self.extensions.are_loaded() => {
                self.view_ended(Some(id));
            }
            ViewEvent::Failed(Failure::Engine) => self.engine_failed(),
            // The user can wait or close the tab.
            ViewEvent::Failed(Failure::Unresponsive) => {}
            ViewEvent::Focused => {
                // The news can be old: a line of a menu gives the keyboard to the page, then opens something in the bars.
                let has_keyboard = tab.view.as_ref().is_some_and(View::has_keyboard);
                if let Some(native) = self.native.as_ref().filter(|_| is_active && has_keyboard) {
                    native.bars.page_has_keyboard();
                }
            }
            ViewEvent::Message(_) => {}
        }
    }

    /// The page is gone, and nobody waits for the answers to its questions. It could still ask while
    /// the next one was being opened.
    fn end_page(&mut self, id: TabId) {
        self.questions.leave_page(id);
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.dialog = None;
            tab.outside = None;
        }
    }

    /// The page takes the keyboard, unless the user needs it elsewhere.
    fn focus_arrived_page(&self) {
        if self.layout.focused && !self.layout.overlay && !self.layout.is_typing {
            self.focus_view();
        }
    }

    fn navigation_completed(&mut self, id: TabId, error: Option<LoadError>) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        tab.loading = false;
        let error = match error {
            _ if tab.certificate_refused => LoadError::Certificate,
            error if tab.failed => {
                let address = tab.target.as_ref().map_or(&tab.url, |target| &target.url);
                error.unwrap_or_else(|| self.questions.sign_ins.error_at(id, address))
            }
            // Loaded, stopped by the user, or turned into a download.
            _ => {
                if error.is_some() {
                    tab.miss();
                }
                if !tab.painted {
                    // The user stopped it: nothing takes the place of the picture.
                    self.forget_picture(id);
                }
                return self.end_without_page(id);
            }
        };
        let mut upgraded_from = None;
        if let Some(target) = tab.target.take() {
            tab.url = target.url;
            upgraded_from = target.upgraded_from;
        }
        let stopped = tab
            .stopped
            .take()
            .filter(|(address, time)| *address == tab.url && time.elapsed() < STOPPED_DELAY);
        if let Some((address, _)) = stopped {
            tab.problem = Some(Problem::Blocked { address });
            return self.show_active_page();
        }
        if error != LoadError::Other || tab.problem.is_some() || !self.settings.blocker {
            return self.explain_failure(id, error, upgraded_from);
        }
        // The lists may have stopped this page: another explanation would only show for a moment.
        tab.loading = true;
        if let (Some(view), Some(_)) = (&tab.view, &upgraded_from) {
            // The user is going to be asked first.
            view.stop();
        }
        let navigation = tab.navigation;
        let remote = self.queue.remote();
        thread::spawn(move || {
            thread::sleep(REASON_DELAY);
            remote.run(move |app| {
                let tab = app.tabs.get(id);
                if tab.is_some_and(|tab| tab.navigation == navigation) {
                    app.explain_failure(id, error, upgraded_from);
                }
            });
        });
    }

    fn explain_failure(&mut self, id: TabId, error: LoadError, upgraded_from: Option<Url>) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        tab.loading = false;
        if matches!(
            tab.problem,
            Some(Problem::Blocked { .. } | Problem::Phishing { .. })
        ) {
            // Already explained.
        } else if let Some(address) = upgraded_from {
            self.propose_http(id, address.into());
        } else {
            let error = if self.settings.mullvad && is_share(&tab.url) {
                LoadError::Share
            } else {
                error
            };
            tab.problem = Some(Problem::Load { error });
            self.show_active_page();
            if self.settings.mullvad {
                self.check_proxy();
            }
        }
    }
}
