//! Tabs that nobody has looked at for a long time. When the user asked for it, they are closed, and can be opened again
//! from the list of the closed tabs.
//!
//! Such a tab goes to sleep first, even if the memory saver is off: its page is then looked at, and stays open if
//! something is being written in it. Whatever keeps a tab awake keeps it open.

use std::time::{Duration, Instant};

use super::{App, sleep::Step, tab::Tab};
use crate::storage::settings::CloseForgotten;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn delay_of(choice: CloseForgotten) -> Option<Duration> {
    match choice {
        CloseForgotten::Never => None,
        CloseForgotten::Day => Some(DAY),
        CloseForgotten::Week => Some(7 * DAY),
        CloseForgotten::Month => Some(30 * DAY),
    }
}

impl Tab {
    /// Whether it can be closed at this time because nobody needed it for so long. The place of a pinned site is its own,
    /// nothing would be left of a bubble, and a tab that was never seen, such as those of a group that came back, is not
    /// forgotten.
    fn is_forgotten(&self, delay: Duration, now: Instant) -> bool {
        let is_old = now.saturating_duration_since(self.last_needed) >= delay;
        is_old && self.was_chosen && self.pin.is_none() && self.bubble.is_none()
    }
}

impl App {
    /// A hidden site would not be in the list of the closed tabs: its tab stays.
    pub(super) fn is_forgotten(&self, tab: &Tab) -> bool {
        let chosen = delay_of(self.settings.close_forgotten);
        let delay = chosen.map(|chosen| self.options.forget_after.unwrap_or(chosen));
        delay.is_some_and(|delay| tab.is_forgotten(delay, Instant::now()))
            && self.tabs.active_id() != Some(tab.id)
            && !self.veils(tab)
            && self.deepest_step(tab) == Step::Closed
    }

    /// Called before each look at the tabs, which puts to sleep those that still have a view.
    pub(super) fn close_forgotten_tabs(&mut self) {
        let is_working = |tab: &&Tab| self.deepest_step(tab) == Step::Awake;
        let working = self.tabs.iter().filter(is_working).map(|tab| tab.id);
        for id in working.collect::<Vec<_>>() {
            if let Some(tab) = self.tabs.get_mut(id) {
                tab.last_needed = Instant::now();
            }
        }
        let is_asleep = |tab: &&Tab| tab.sleep.step == Step::Closed && tab.view.is_none();
        let asleep = self.tabs.iter().filter(is_asleep);
        let forgotten = asleep.filter(|tab| self.is_forgotten(tab));
        let forgotten: Vec<_> = forgotten.map(|tab| tab.id).collect();
        for id in forgotten {
            self.close_tab(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{
        tab::{Kind, TabId},
        tabs::Tabs,
    };

    #[test]
    fn the_times_that_the_user_can_choose() {
        let days = |choice| delay_of(choice).map(|delay| delay.as_secs() / 86_400);
        assert_eq!(days(CloseForgotten::Never), None);
        assert_eq!(days(CloseForgotten::Day), Some(1));
        assert_eq!(days(CloseForgotten::Week), Some(7));
        assert_eq!(days(CloseForgotten::Month), Some(30));
    }

    #[test]
    fn a_tab_is_forgotten_once_nobody_has_needed_it_for_so_long() {
        let mut tab = Tab::new(1, Kind::Page);
        let after = |tab: &Tab, time| tab.is_forgotten(DAY, tab.last_needed + time);
        assert!(!after(&tab, 30 * DAY));
        tab.was_chosen = true;
        assert!(!after(&tab, Duration::ZERO));
        assert!(!after(&tab, DAY - Duration::from_secs(1)));
        assert!(after(&tab, DAY));
        assert!(after(&tab, 30 * DAY));
        tab.pin = Some(1);
        assert!(!after(&tab, 30 * DAY));
    }

    #[test]
    fn the_time_starts_when_the_user_leaves_the_tab() {
        let mut tabs = Tabs::default();
        let ids = [1, 2, 3].map(|_| tabs.add(Kind::Page, None).id);
        let start = Instant::now();
        for tab in tabs.iter_mut() {
            tab.last_needed = start;
        }
        let needed = |tabs: &Tabs, id: TabId| tabs.get(id).unwrap().last_needed;
        std::thread::sleep(Duration::from_millis(2));
        tabs.select(ids[0]);
        tabs.select(ids[1]);
        assert!(needed(&tabs, ids[0]) > start);
        assert!(needed(&tabs, ids[1]) > start);
        assert_eq!(needed(&tabs, ids[2]), start);
    }
}
