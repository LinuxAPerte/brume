//! Opening addresses, and what replaces a page that cannot be shown.

use serde_json::json;
use url::Url;

use super::{
    App, address,
    early::{LATE, LATE_TIMER},
    opening::{Pending, Problem, Target},
    queue::Stop,
    tab::{Kind, Tab, TabId},
};
use crate::{
    engine::{Navigation, sign_in::Credentials, view::View},
    privacy::{https::is_local, links, site::site_of},
};

/// Time left to a server to answer over HTTPS before proposing HTTP. Some old servers never say
/// that they refuse the connection.
const UPGRADE_TIMEOUT: u32 = 8000;
/// Timers with this bit belong to a tab.
const UPGRADE_TIMER: usize = 1 << 32;
pub(super) const CLOSE_TIMER: usize = 1 << 33;

impl App {
    pub(super) fn go(&mut self, url: &Url, new_tab: bool, background: bool) {
        match self.tabs.active() {
            Some(tab) if !new_tab && tab.kind != Kind::Settings => {
                let id = tab.id;
                self.open(id, url);
                self.leave_bars();
                self.focus_view();
            }
            _ => {
                self.open_in_new_tab(url, background);
            }
        }
    }

    /// Opens or searches what the user typed.
    pub(super) fn open_typed(&mut self, input: &str, new_tab: bool, background: bool) {
        if let Some(url) = address::resolve(input, self.settings.search_address()) {
            let open = self.where_it_is_open(&url);
            // The page opens as the user asked. The message then leads to the tab where it already was.
            self.go(&url, new_tab, background);
            #[cfg(windows)]
            self.offer_extension(&url);
            if let Some(tab) = open {
                self.send(&json!({ "type": "toast", "code": "already-open", "tab": tab }));
            }
        } else if address::holds_password(input) {
            self.toast("password-kept");
        }
    }

    /// Tells the interface what a text means, while the user types it.
    pub(super) fn guess(&self, input: &str) {
        let address = address::as_address(input.trim()).map(|mut url| {
            Credentials::take_from(&mut url);
            String::from(url)
        });
        self.send(&json!({
            "type": "guess",
            "input": input,
            "isRefused": address.is_none() && address::holds_password(input),
            "address": address,
        }));
    }

    /// Opens an address chosen by the user in this tab.
    pub(super) fn open(&mut self, tab: TabId, url: &Url) {
        self.policy.forget(tab);
        self.load(tab, self.chosen(url));
    }

    /// Address chosen by the user, without what follows them, nor its password.
    pub(super) fn chosen(&self, url: &Url) -> Target {
        let mut url = if self.settings.clean_links {
            links::clean(url)
        } else {
            url.clone()
        };
        let credentials = Credentials::take_from(&mut url);
        Target {
            credentials,
            ..Target::chosen(url.into())
        }
    }

    pub(super) fn load(&mut self, id: TabId, target: Target) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        // The page of a closed bubble stays: another address goes elsewhere.
        if tab.is_cut() {
            if let Ok(url) = Url::parse(&target.url) {
                self.open_in_new_tab(&url, false);
            }
            return;
        }
        if target.asked.is_some() {
            self.policy.choose(id, &target.url);
        }
        let url = target.url.clone();
        let is_foreign = target.is_foreign;
        tab.kind = Kind::Page;
        let is_busy = tab.aim(target);
        tab.leave_problem();
        tab.dialog = None;
        tab.outside = None;
        // The next page has its own question before the tab closes.
        tab.is_closing = false;
        tab.way = None;
        tab.loading = true;
        match &tab.view {
            Some(view) => {
                // Without a word, the engine ignores the address that it is already opening.
                if is_busy {
                    view.stop();
                }
                // Same for the part of the page that it already shows.
                let is_shown = url.contains('#') && view.url().as_ref() == Some(&url);
                if !self.blocker.is_ready() {
                    // An extension has just destroyed it: the address waits, as in a tab without a view.
                    tab.pending = Some(Pending::Open);
                    self.window.set_timer(LATE_TIMER, LATE);
                } else if is_shown {
                    view.reload();
                } else if view.open(&url, is_foreign).is_err() {
                    self.policy.give_up(id);
                    tab.loading = false;
                    tab.target = None;
                    tab.url = url;
                    tab.problem = Some(Problem::Load {
                        error: crate::engine::LoadError::Other,
                    });
                }
            }
            None => {
                tab.pending = Some(Pending::Open);
                self.wake_tab(id);
            }
        }
        self.show_active_page();
    }

    pub(super) fn navigation_stopped(&mut self, id: TabId, navigation: Navigation, stop: Stop) {
        // The page being left must not come back in the place of the next one.
        if self.policy.is_overtaken(id, navigation.id) {
            return;
        }
        if navigation.by_user {
            self.questions.sign_ins.forget(id);
            if let Some(tab) = self.tabs.get_mut(id) {
                tab.may_ask_again();
            }
        }
        match stop {
            Stop::Upgrade(secure) => {
                let expected = self
                    .tabs
                    .get_mut(id)
                    .filter(|tab| tab.is_expected(&navigation))
                    .and_then(|tab| tab.target.take());
                let (asked, is_foreign, credentials) = expected
                    .map_or((None, false, None), |target| {
                        (target.asked, target.is_foreign, target.credentials)
                    });
                let target = Target {
                    asked: if navigation.redirected {
                        asked
                    } else {
                        asked.map(|_| secure.to_string())
                    },
                    url: secure.into(),
                    upgraded_from: Url::parse(&navigation.url).ok(),
                    is_foreign,
                    credentials,
                };
                self.window
                    .set_timer(UPGRADE_TIMER | id as usize, UPGRADE_TIMEOUT);
                self.load(id, target);
            }
            Stop::Unavailable => self.propose_http(id, navigation.url),
            Stop::Phishing => self.warn_of_phishing(id, navigation.url),
            Stop::Outside => {
                // Typed by the user: no page comes, and the one on the screen stays.
                self.policy.give_up(id);
                if self
                    .tabs
                    .get(id)
                    .is_some_and(|tab| tab.is_expected(&navigation))
                {
                    self.end_without_page(id);
                }
                self.ask_from_page(id, navigation.url, navigation.by_user);
            }
        }
    }

    /// Asks before opening a page without encryption.
    pub(super) fn propose_http(&mut self, id: TabId, address: String) {
        self.ask_before(id, Problem::Unencrypted { address });
    }

    /// Asks before opening a page that pretends to be another one.
    pub(super) fn warn_of_phishing(&mut self, id: TabId, address: String) {
        self.ask_before(id, Problem::Phishing { address });
    }

    fn ask_before(&mut self, id: TabId, problem: Problem) {
        if let Some(tab) = self.tabs.get_mut(id) {
            if let Some(view) = &tab.view {
                view.stop();
            }
            tab.loading = false;
            tab.target = None;
            if let Problem::Unencrypted { address } | Problem::Phishing { address } = &problem {
                tab.url.clone_from(address);
            }
            tab.problem = Some(problem);
        }
        self.show_active_page();
        if self.tabs.active_id() == Some(id) && !self.layout.is_typing {
            self.focus_view();
        }
    }

    /// The encrypted version did not answer in time, unless the tab is on its way elsewhere.
    fn upgrade_expired(&mut self, id: TabId) {
        let target = self.tabs.get_mut(id).and_then(|tab| tab.target.as_mut());
        if let Some(address) = target.and_then(|target| target.upgraded_from.take()) {
            self.propose_http(id, address.into());
        }
    }

    /// Handles a timer set for a tab.
    pub(super) fn tab_timer(&mut self, timer: usize) {
        let id = timer as TabId;
        if timer & UPGRADE_TIMER != 0 {
            self.window.stop_timer(timer);
            self.upgrade_expired(id);
        } else if timer & CLOSE_TIMER != 0 {
            self.window.stop_timer(timer);
            self.close_silent_tab(id);
        }
    }

    /// Opens the page of the warning without encryption.
    pub(super) fn accept_http(&mut self, remember: bool) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let Some(Problem::Unencrypted { address }) = &tab.problem else {
            return;
        };
        let (id, Ok(url)) = (tab.id, Url::parse(address)) else {
            return;
        };
        if let Some(site) = site_of(&url) {
            if remember {
                self.settings.http_sites.insert(site);
                self.save_settings();
                self.apply_https_rules();
            } else {
                self.policy
                    .https
                    .borrow_mut()
                    .session_exceptions
                    .insert(site);
            }
        }
        self.open_after_configuration(id, url);
    }

    pub(super) fn apply_https_rules(&self) {
        let mut rules = self.policy.https.borrow_mut();
        rules.enabled = self.settings.https_only;
        rules.exceptions.clone_from(&self.settings.http_sites);
    }

    pub(super) fn on_page(&self, action: impl FnOnce(&View)) {
        if let Some(view) = self.tabs.active().and_then(|tab| tab.view.as_ref()) {
            action(view);
        }
    }

    pub(super) fn reload(&mut self) {
        let Some(tab) = self.tabs.active_mut() else {
            return;
        };
        if tab.kind != Kind::Page {
            return;
        }
        let id = tab.id;
        // The switch of a site changes the rules just before.
        if self.blocker.is_configuring() {
            tab.loading = true;
            self.after_configuration.push((id, None));
        } else {
            self.reload_tab(id);
        }
    }

    pub(super) fn reload_tab(&mut self, id: TabId) {
        let Some(tab) = self.tabs.get(id) else {
            return;
        };
        match &tab.view {
            Some(view) if tab.problem.is_none() && self.blocker.is_ready() => view.reload(),
            // After an error the page of the engine is empty: open the address again. Without the blocker, it waits.
            _ => {
                let target = Target::chosen(tab.shown_url().to_owned());
                self.policy.forget(id);
                self.load(id, target);
            }
        }
    }

    pub(super) fn stop(&mut self) {
        self.on_page(View::stop);
        if let Some(id) = self.tabs.active_id() {
            self.policy.give_up(id);
            self.end_without_page(id);
        }
    }

    /// The navigation ended without a new page.
    pub(super) fn end_without_page(&mut self, id: TabId) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        let comes_back = tab.covered && tab.painted;
        tab.loading = false;
        tab.give_up();
        if comes_back {
            self.show_active_page();
        }
        self.ask_late_sign_ins(id);
    }

    /// The navigation did not happen: shows the address of the current page again.
    pub(super) fn stay_on_page(&mut self) {
        if let Some(tab) = self.tabs.active_mut() {
            tab.problem = None;
        }
        self.stop();
        self.show_active_page();
        self.focus_view();
    }

    /// How the connection of a tab must be described.
    pub(super) fn connection(tab: &Tab) -> &'static str {
        let is_waiting = !tab.has_content()
            || tab
                .target
                .as_ref()
                .is_some_and(|target| target.asked.is_some());
        match tab.problem {
            _ if tab.kind != Kind::Page => return "local",
            Some(Problem::Load { .. } | Problem::Blocked { .. } | Problem::Phishing { .. }) => {
                return "none";
            }
            None if is_waiting => return "none",
            _ => {}
        }
        match Url::parse(&tab.url) {
            Ok(url) if url.scheme() == "https" => "secure",
            Ok(url) if url.scheme() == "http" && !is_local(&url) => "insecure",
            _ => "local",
        }
    }
}
