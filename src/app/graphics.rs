//! Gives back the memory that the engine keeps to draw pages that are gone, by starting its graphics process
//! again. The engine draws nothing for a fifth of a second: a still picture of the window hides it.

use std::time::{Duration, Instant};

use super::{App, tab::Tab};
use crate::{platform::window::Cover, privacy::blocker::Seen, storage::settings::MemorySaver};

pub(super) const COVER_TIMER: usize = 9;

/// Below this, there is not enough to win.
const WORTH_IT: u64 = 220_000_000;
/// The same, compared with a new process: some graphics cards need more memory than others.
const GROWTH: f64 = 1.3;
const INTERVAL: Duration = Duration::from_secs(10 * 60);
/// The same, once half of the pages have left.
const SHORT_INTERVAL: Duration = Duration::from_secs(60);
/// Time without a page that arrives.
const SETTLED: Duration = Duration::from_secs(20);
/// Milliseconds without a key or a move of the mouse in the page.
const QUIET: f64 = 5000.0;
/// Time without a gesture in the interface, which says them at most every two seconds.
const HANDS_OFF: Duration = Duration::from_secs(7);
/// Time before the pages are asked again, when one of them was in the way.
const AGAIN: Duration = Duration::from_secs(60);
/// Time left to the pages to answer.
const PATIENCE: Duration = Duration::from_secs(2);
/// Milliseconds left to the new process to draw the window.
const COVERED: u32 = 700;

#[derive(Default)]
pub struct Graphics {
    renewed: Option<Instant>,
    /// Memory of the process once it had drawn the page again, and the number of pages at that time.
    fresh: Option<(u64, usize)>,
    asked: Option<Instant>,
    /// Number of pages in the engine, and the highest one for this process.
    pages: usize,
    most: usize,
    /// When a page arrived.
    changed: Option<Instant>,
    /// The last gesture in the interface.
    touched: Option<Instant>,
    cover: Option<Cover>,
}

impl Graphics {
    /// A short load can happen between two looks at the tabs.
    pub fn page_arrives(&mut self) {
        self.changed = Some(Instant::now());
    }

    pub fn touch(&mut self) {
        self.touched = Some(Instant::now());
    }

    fn is_in_use(&self) -> bool {
        self.touched.is_some_and(|time| time.elapsed() < HANDS_OFF)
    }

    fn count(&mut self, pages: usize) {
        if pages > self.pages {
            self.page_arrives();
        } else if pages < self.pages {
            // The page that was in the way may be the one that left.
            self.asked = None;
        }
        self.pages = pages;
        self.most = self.most.max(pages);
    }

    /// The process still holds what the pages that left needed.
    fn is_half_empty(&self) -> bool {
        self.most > 1 && 2 * self.pages <= self.most
    }
}

/// Tells whether a new process would hold much less than `memory`.
fn is_worth_it(memory: u64, fresh: Option<(u64, usize)>, pages: usize) -> bool {
    // With fewer pages, it would hold less than the last one did.
    let same = fresh.filter(|(_, known)| pages >= *known);
    memory >= WORTH_IT && same.is_none_or(|(fresh, _)| memory as f64 >= fresh as f64 * GROWTH)
}

impl App {
    /// Called every few seconds. Asks the pages whether they show something that would be lost.
    pub(super) fn renew_graphics_if_useful(&mut self) {
        let is_moving = |tab: &Tab| tab.loading || tab.is_capturing;
        let pages = self.tabs.iter().filter(|tab| tab.view.is_some());
        let (count, is_busy) = pages.fold((0, false), |(count, is_busy), tab| {
            (count + 1, is_busy || is_moving(tab))
        });
        self.graphics.count(count);
        if is_busy {
            self.graphics.page_arrives();
        }
        // The process grows with the pages: it is better replaced after they have left.
        let is_waiting =
            !self.graphics.is_half_empty() && self.tabs.iter().any(|tab| self.will_close_soon(tab));
        if is_waiting || !self.can_renew_graphics() {
            return;
        }
        self.graphics.asked = Some(Instant::now());
        for tab in self.tabs.iter_mut() {
            // A page that is stopped cannot answer, and has not changed since.
            if tab.view.is_some() && !tab.sleep.is_stopped() {
                tab.draws = None;
                if let Some(number) = tab.extension_id {
                    self.blocker.look_at(number, tab.sleep.turn);
                }
            }
        }
        self.renew_graphics_if_possible();
    }

    /// The picture would show what the veil hides, or cover what the user is doing.
    fn may_cover(&self) -> bool {
        !self.veil.is_drawn()
            && !self.layout.overlay
            && !self.layout.is_typing
            && !self.graphics.is_in_use()
    }

    fn can_renew_graphics(&mut self) -> bool {
        let is_past = |time: Option<Instant>, wait| time.is_none_or(|it| it.elapsed() >= wait);
        if self.settings.memory_saver == MemorySaver::Off
            || !self.may_cover()
            || !is_past(self.graphics.changed, SETTLED)
            || !is_past(self.graphics.asked, AGAIN)
        {
            return false;
        }
        let memory = self
            .engine
            .environment()
            .and_then(|it| it.graphics_memory());
        let Some(memory) = memory else { return false };
        if self.graphics.renewed.is_some() && self.graphics.fresh.is_none() {
            self.graphics.fresh = Some((memory, self.graphics.pages));
        }
        let interval = if self.graphics.is_half_empty() {
            SHORT_INTERVAL
        } else {
            INTERVAL
        };
        is_past(self.graphics.renewed, interval)
            && is_worth_it(memory, self.graphics.fresh, self.graphics.pages)
    }

    /// Called when a page has answered.
    pub(super) fn note_drawing(&mut self, seen: &Seen) {
        let is_active = self.tabs.active().and_then(|tab| tab.extension_id) == Some(seen.tab);
        let is_used = is_active && seen.quiet < QUIET;
        let is_this = |tab: &&mut Tab| tab.extension_id == Some(seen.tab);
        if let Some(tab) = self.tabs.iter_mut().find(is_this) {
            tab.draws = Some(seen.draws || is_used);
        }
        self.renew_graphics_if_possible();
    }

    fn renew_graphics_if_possible(&mut self) {
        let is_asked = |time: Instant| time.elapsed() < PATIENCE;
        let is_ready = |tab: &Tab| tab.view.is_none() || tab.draws == Some(false);
        if !self.graphics.asked.is_some_and(is_asked) || !self.tabs.iter().all(is_ready) {
            return;
        }
        // The pages took their time to answer.
        if !self.may_cover() {
            return;
        }
        let Some(environment) = self.engine.environment() else {
            return;
        };
        let cover = if self.window.is_minimized() {
            None
        } else {
            let Ok(cover) = self.window.cover() else {
                return;
            };
            self.window.set_timer(COVER_TIMER, COVERED);
            Some(cover)
        };
        environment.renew_graphics();
        self.graphics = Graphics {
            renewed: Some(Instant::now()),
            pages: self.graphics.pages,
            most: self.graphics.pages,
            changed: Some(Instant::now()),
            cover,
            ..Graphics::default()
        };
    }

    pub(super) fn uncover(&mut self) {
        self.window.stop_timer(COVER_TIMER);
        self.graphics.cover = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_process_is_wanted_after_a_growth_or_with_fewer_pages() {
        assert!(!is_worth_it(150_000_000, None, 1));
        assert!(is_worth_it(320_000_000, None, 10));
        let fresh = Some((300_000_000, 10));
        assert!(!is_worth_it(320_000_000, fresh, 10));
        assert!(is_worth_it(400_000_000, fresh, 10));
        assert!(is_worth_it(320_000_000, fresh, 1));
    }
}
