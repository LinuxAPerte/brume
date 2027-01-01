//! Brume as the browser that opens the links of the other programs. The installer declares it, and only the person can
//! choose it, on a page of the system. Brume proposes it once, after some days.

use std::thread;

use super::{App, tab::Kind};
use crate::platform::applications;

/// Days when Brume was opened before it proposes itself. Never the first one.
const DAYS: u8 = 4;
const SECONDS_IN_A_DAY: u64 = 24 * 60 * 60;

#[derive(Default)]
pub struct DefaultBrowser {
    /// `None` when the system does not know this copy of Brume.
    pub is_chosen: Option<bool>,
    pub is_offered: bool,
}

impl App {
    /// Called once at each start.
    pub(super) fn count_the_day(&mut self) {
        let today = crate::clock::now() / SECONDS_IN_A_DAY;
        let is_new = self.settings.days < DAYS && self.settings.last_day != today;
        if is_new {
            self.settings.days += 1;
            self.settings.last_day = today;
            self.save_settings();
        }
        let is_the_day = is_new && self.settings.days == DAYS;
        self.ask_the_system(move |app| {
            app.default_browser.is_offered =
                is_the_day && app.default_browser.is_chosen == Some(false);
        });
    }

    /// The person may come back from the page of the system.
    pub(super) fn look_for_the_default_browser(&self) {
        let is_shown = |tab: &super::tab::Tab| tab.kind == Kind::Settings;
        if self.tabs.active().is_some_and(is_shown) || self.default_browser.is_offered {
            self.ask_the_system(|app| {
                app.default_browser.is_offered &= app.default_browser.is_chosen == Some(false);
            });
        }
    }

    /// On another thread: the window does not wait for the registry.
    fn ask_the_system(&self, then: impl FnOnce(&mut Self) + Send + 'static) {
        let stand_in = self.options.default_browser.clone();
        let remote = self.queue.remote();
        thread::spawn(move || {
            let is_chosen = match stand_in.map(std::fs::read_to_string) {
                Some(text) => Some(text.is_ok_and(|text| text == "chosen")),
                None => applications::is_default_browser(),
            };
            remote.run(move |app| {
                app.default_browser.is_chosen = is_chosen;
                then(app);
            });
        });
    }

    pub(super) fn choose_browser(&mut self) {
        let is_open = match &self.options.default_browser {
            Some(stand_in) => std::fs::write(stand_in, "asked").is_ok(),
            None => applications::choose_browser(),
        };
        if !is_open {
            return self.toast("default-browser-failed");
        }
        self.look_for_the_default_browser();
    }
}
