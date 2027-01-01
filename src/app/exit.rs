//! The end of the engine: its last pages are heard before it stops. When the program ends, its data is then erased.

use std::{collections::BTreeSet, path::PathBuf, thread};

use super::{
    App,
    fatal::Fatal,
    lifecycle::{PROXY_TIMER, Phase},
    opening::Pending,
    questions::Texts,
    tab::{Kind, Tab, TabId},
};
use crate::{engine::view::PAGE_PROFILE, import, privacy::site_data, timeline::mark};

pub(super) const GOODBYE_TIMER: usize = 12;
pub(super) const TEXT_TIMER: usize = 18;
/// Longest time left to the pages to say whether they hold a text.
const TEXT_PATIENCE: u32 = 700;
/// What is added when none of them is known to hold one.
const LATE_PATIENCE: u32 = 2000;
/// The turn of the looks that this file asks for.
pub(super) const LEAVING: u32 = u32::MAX;
/// Stands for a page whose number is not known yet: its tab has just been opened.
const NEW_PAGE: i64 = i64::MIN;
/// How often the pages that speak as they close are looked at.
const GOODBYE: u32 = 50;

impl App {
    /// The browser cannot work: it leaves like at any other time, then `start` returns the reason.
    pub(super) fn fail(&mut self, reason: Fatal) {
        self.failure = Some(reason);
        self.exit();
    }

    /// The user closes the window.
    pub(super) fn request_exit(&mut self) {
        self.prepare_exit(false);
    }

    pub(super) fn prepare_exit(&mut self, is_unasked: bool) {
        self.questions.is_exit_unasked = is_unasked;
        if self.engine.phase == Phase::Leaving {
            return;
        }
        if !self.outbox.ready && self.native.is_none() {
            // Nobody could ask.
            return self.exit();
        }
        if !self.questions.texts.waiting.is_empty() {
            return;
        }
        // What was typed a moment ago is not known yet: the page on the screen is asked in any case.
        let shown = self
            .tabs
            .active_id()
            .filter(|_| self.blocker.can_ask() == Some(true));
        let waiting: BTreeSet<_> = (self.awake_tabs())
            .filter(|tab| !tab.work.may_hold_text())
            .filter(|tab| tab.work.is_written() || Some(tab.id) == shown)
            .map(|tab| tab.extension_id.unwrap_or(NEW_PAGE))
            .collect();
        for &page in &waiting {
            if page == NEW_PAGE {
                self.blocker.look_for_tabs();
            } else {
                self.blocker.look_at(page, LEAVING);
            }
        }
        let is_known = waiting.is_empty();
        self.questions.texts = Texts {
            waiting,
            ..Texts::default()
        };
        if is_known {
            self.leave_or_ask();
        } else {
            self.window.set_timer(TEXT_TIMER, TEXT_PATIENCE);
        }
    }

    /// A page with a text is never suspended.
    fn awake_tabs(&self) -> impl Iterator<Item = &Tab> {
        let is_awake = |tab: &&Tab| tab.view.is_some() && !tab.sleep.is_stopped();
        self.tabs.iter().filter(is_awake)
    }

    /// A page that gives no answer may hold a text if one was written there. This can be heard after the page was asked.
    fn count_texts(&self) -> usize {
        let answers = &self.questions.texts.answers;
        let holds_text = |tab: &&Tab| {
            let answer = tab.extension_id.and_then(|page| answers.get(&page));
            answer.copied().unwrap_or_else(|| tab.work.is_written())
        };
        self.awake_tabs().filter(holds_text).count()
            + usize::from(self.blocker.has_text_of_unknown_tab())
    }

    /// The numbers of the pages are known now.
    pub(super) fn ask_new_page(&mut self) {
        let texts = &mut self.questions.texts;
        if !texts.waiting.remove(&NEW_PAGE) {
            return;
        }
        if let Some(page) = self.tabs.active().and_then(|tab| tab.extension_id) {
            texts.waiting.insert(page);
            self.blocker.look_at(page, LEAVING);
        } else if texts.waiting.is_empty() {
            self.leave_or_ask();
        }
    }

    /// `is_typed` is missing for a page that the scripts cannot enter.
    pub(super) fn text_seen(&mut self, page: i64, is_typed: Option<bool>) {
        let texts = &mut self.questions.texts;
        if !texts.waiting.remove(&page) {
            return;
        }
        texts.answers.extend(is_typed.map(|it| (page, it)));
        if texts.waiting.is_empty() {
            self.leave_or_ask();
        }
    }

    pub(super) fn texts_unseen(&mut self) {
        self.window.stop_timer(TEXT_TIMER);
        if self.questions.texts.waiting.is_empty() {
            // The user chose to stay meanwhile.
            return;
        }
        // On a busy computer, a page can be late to say that a text was started.
        if self.count_texts() == 0 && !self.questions.texts.is_late {
            self.questions.texts.is_late = true;
            return self.window.set_timer(TEXT_TIMER, LATE_PATIENCE);
        }
        self.leave_or_ask();
    }

    fn leave_or_ask(&mut self) {
        self.window.stop_timer(TEXT_TIMER);
        self.questions.texts = Texts {
            found: self.count_texts(),
            ..Texts::default()
        };
        let questions = &self.questions;
        if self.downloads.running() == 0 && questions.texts.found == 0 && !questions.is_exit_unasked
        {
            return self.exit();
        }
        self.questions.leaving = true;
        if self.outbox.ready {
            return self.open_panel("question");
        }
        // The bars ask it themselves.
        self.publish();
    }

    pub(super) fn answer_leaving(&mut self, leaves: bool) {
        if leaves {
            self.questions.leaving = false;
            self.exit();
        } else {
            self.stay();
        }
    }

    /// Brume was about to leave, and does not.
    pub(super) fn stay(&mut self) {
        self.questions.leaving = false;
        self.questions.is_exit_unasked = false;
        self.questions.texts = Texts::default();
        self.updates.restarts = false;
    }

    pub(super) fn exit(&mut self) {
        self.settings.window = self.window.placement();
        self.window.hide();
        self.save_settings();
        self.keep_groups();
        self.end_session();
        #[cfg(not(windows))]
        self.end_cookies();
        self.save_again();
        // Other starts now wait until the data is erased.
        self.instance.refuse(&self.window);
        for id in self.sealed_tabs() {
            if let Some(tab) = self.tabs.close(id) {
                self.park_tab(tab);
            }
        }
        self.part_with_engine(Phase::Leaving);
    }

    /// Starts the engine again with other options. The tabs come back.
    pub(super) fn restart_engine(&mut self) {
        if self.engine.phase != Phase::Running {
            return;
        }
        #[cfg(not(windows))]
        self.keep_last_cookies();
        let mut sealed = self.sealed_tabs();
        // The way out of a bubble is cut before its view is closed.
        sealed.retain(|&id| self.tabs.get(id).is_some_and(|tab| tab.bubble.is_none()));
        if sealed.is_empty() {
            return self.part_with_engine(Phase::Restarting);
        }
        // No other view is made meanwhile: it would have the former options.
        self.engine.phase = Phase::Restarting;
        self.engine.is_parting = true;
        for id in sealed {
            self.part_with_view(id, move |app| {
                if let Some(tab) = app.tabs.get_mut(id) {
                    tab.pending = Some(Pending::Open);
                }
            });
        }
        self.queue.then(|app| {
            if app.engine.is_parting && app.engine.phase == Phase::Restarting {
                app.part_with_engine(Phase::Restarting);
            }
        });
    }

    /// Those whose page can send what was typed in it as it closes.
    fn sealed_tabs(&self) -> Vec<TabId> {
        let sealed = self.tabs.iter().filter(|tab| tab.sealing.can_speak());
        sealed.map(|tab| tab.id).collect()
    }

    /// Every page goes now, and the engine once the parked ones have nothing left to say.
    fn part_with_engine(&mut self, next: Phase) {
        self.leave_pages(next);
        let mut parked = self.downloads.parked.iter();
        if parked.any(|tab| tab.sealing.can_speak()) {
            self.engine.is_parting = true;
            self.window.set_timer(GOODBYE_TIMER, GOODBYE);
        } else {
            self.end_goodbyes();
            self.release_engine();
        }
    }

    /// Stops the engine without waiting for anything.
    pub(super) fn stop_engine(&mut self, next: Phase) {
        self.leave_pages(next);
        self.end_goodbyes();
        self.release_engine();
    }

    /// Closes every page that is not parked.
    pub(super) fn leave_pages(&mut self, next: Phase) {
        mark("the engine must stop");
        self.engine.phase = next;
        self.menu = None;
        self.questions.forget_all();
        self.forget_capture();
        self.outbox.reset();
        self.layout.overlay = false;
        if self.layout.page_fullscreen {
            self.layout.page_fullscreen = false;
            self.window.set_fullscreen(self.layout.user_fullscreen);
            self.end_notice();
        }
        self.window.stop_timer(PROXY_TIMER);
        self.end_bubbles();
        for tab in self.tabs.iter_mut() {
            // The window that a page opened is gone with it: its address stays.
            let is_opening = matches!(tab.pending, Some(Pending::Attach(_)));
            if is_opening || tab.view.is_some() && tab.kind == Kind::Page {
                tab.pending = Some(Pending::Open);
            }
            tab.lose_view();
        }
        if let (Some(tab), true) = (self.tabs.active_mut(), next == Phase::Restarting) {
            tab.loading = tab.kind == Kind::Page;
        }
    }

    pub(super) fn end_goodbyes(&mut self) {
        self.engine.is_parting = false;
        self.window.stop_timer(GOODBYE_TIMER);
    }

    pub(super) fn wait_for_goodbyes(&mut self) {
        let parked = self.downloads.parked.iter().map(|tab| &tab.sealing);
        let mut speaking = parked
            .filter(|sealing| sealing.can_speak() && !sealing.has_finished())
            .peekable();
        let is_endless = speaking.peek().is_some();
        if speaking.any(|sealing| !sealing.is_endless()) {
            return;
        }
        self.end_goodbyes();
        if is_endless {
            // Closing its view would let go what it holds.
            self.engine.end_process();
        }
        self.release_engine();
    }

    pub(super) fn erase_and_quit(&self) {
        let engine: PathBuf = self.paths.engine.clone();
        let kept = self.settings.sites_to_keep();
        let extensions = self.settings.extensions_to_keep();
        let copies = self.paths.import.clone();
        let remote = self.queue.remote();
        thread::spawn(move || {
            import::forget_copies(&copies);
            // If this fails, the next start tries again before opening anything.
            let _ = site_data::prune(&engine, &kept, &extensions, PAGE_PROFILE);
            remote.run(|app| app.window.quit());
        });
    }
}
