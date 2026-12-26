//! The end of the engine: its last pages are heard before it stops. When the program ends, its data is then erased.

use std::{path::PathBuf, thread};

use super::{
    App,
    fatal::Fatal,
    lifecycle::{PROXY_TIMER, Phase},
    opening::Pending,
    tab::{Kind, TabId},
};
use crate::{engine::view::PAGE_PROFILE, import, privacy::site_data, timeline::mark};

pub(super) const GOODBYE_TIMER: usize = 12;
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
        if self.engine.phase == Phase::Leaving {
            return;
        }
        if self.downloads.running() > 0 && (self.outbox.ready || self.native.is_some()) {
            self.questions.leaving = true;
            if self.outbox.ready {
                return self.open_panel("question");
            }
            // The bars ask it themselves.
            return self.publish();
        }
        self.exit();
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
        self.updates.restarts = false;
    }

    pub(super) fn exit(&mut self) {
        self.settings.window = self.window.placement();
        self.window.hide();
        self.save_settings();
        self.keep_groups();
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
        let kept: Vec<_> = self.settings.kept_sites.iter().cloned().collect();
        let copies = self.paths.import.clone();
        let remote = self.queue.remote();
        thread::spawn(move || {
            import::forget_copies(&copies);
            // If this fails, the next start tries again before opening anything.
            let _ = site_data::prune(&engine, &kept, PAGE_PROFILE);
            remote.run(|app| app.window.quit());
        });
    }
}
