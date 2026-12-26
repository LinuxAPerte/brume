//! Steps of the sleep of a tab, and when they come.

use std::time::{Duration, Instant};

use serde::Serialize;

use crate::storage::settings::MemorySaver;

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    #[default]
    Awake,
    /// The engine keeps as little memory as it can.
    Light,
    /// The scripts are stopped.
    Suspended,
    /// The view is closed. The address and the place in the page are kept.
    Closed,
}

/// Time out of sight before the last two steps. The first one does not wait.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Delays {
    /// For a page that cannot be closed: it may still be working for the user.
    pub suspended: Duration,
    pub closed: Duration,
    /// For the tab that the user has just left, and often comes back to.
    pub last_closed: Duration,
}

impl Delays {
    pub fn of(mode: MemorySaver) -> Option<Self> {
        let minutes = |suspended: u64, closed: u64, last_closed: u64| Self {
            suspended: Duration::from_secs(60 * suspended),
            closed: Duration::from_secs(60 * closed),
            last_closed: Duration::from_secs(60 * last_closed),
        };
        match mode {
            MemorySaver::Economical => Some(minutes(1, 1, 1)),
            MemorySaver::Balanced => Some(minutes(5, 1, 2)),
            MemorySaver::Off => None,
        }
    }

    /// For a tab that was chosen to give memory back, when the computer has almost none left. The one that the user has just
    /// left still waits: opening it again and again would need more. A page that cannot be closed may work for the user: it is not
    /// stopped sooner, which would give little.
    pub fn when_short(self) -> Self {
        Self {
            closed: self.closed.min(Duration::from_secs(10)),
            last_closed: self.last_closed.min(Duration::from_secs(60)),
            ..self
        }
    }

    /// Time before a page that was in use is looked at again.
    pub fn patience(self) -> Duration {
        self.suspended.min(self.closed) / 10
    }

    /// Step of a page that can go as far as `deepest`.
    pub fn step_after(self, hidden: Duration, is_last_left: bool, deepest: Step) -> Step {
        let closed = if is_last_left {
            self.last_closed
        } else {
            self.closed
        };
        match deepest {
            Step::Closed if hidden >= closed => Step::Closed,
            Step::Closed | Step::Suspended if hidden >= self.suspended => Step::Suspended,
            Step::Awake => Step::Awake,
            _ => Step::Light,
        }
    }
}

#[derive(Default)]
pub struct Sleep {
    pub step: Step,
    pub hidden_since: Option<Instant>,
    pub looked_at: Option<Instant>,
    /// Changes when the user comes back or when another page arrives. A look asked for before is too old.
    pub turn: u32,
    pub place: Option<Place>,
    /// The page was opened again, but the user has not come back to it: its own place says nothing.
    pub is_unseen: bool,
    /// The user asked for it, whatever the settings say.
    pub is_wanted: bool,
    /// The view was closed sooner than usual because the computer had almost no memory left. The user is told.
    pub gave_memory: bool,
    /// When the engine was asked for a picture of the page.
    pub pictured: Option<Instant>,
    pub picture: Option<Picture>,
}

/// What the page looked like, shown until it is drawn again.
pub struct Picture {
    pub url: String,
    /// Never used twice: the interface would show an old one.
    pub version: u32,
}

impl Sleep {
    /// The scripts of the page do not run.
    pub fn is_stopped(&self) -> bool {
        self.step == Step::Suspended
    }

    /// The engine is drawing the page. Its scripts do not run.
    pub fn is_being_pictured(&self) -> bool {
        self.pictured.is_some() && self.picture.is_none()
    }

    pub fn forget_looks(&mut self) {
        self.turn = self.turn.wrapping_add(1);
    }
}

/// What is needed to show a page again as the user left it.
pub struct Place {
    pub url: String,
    pub x: f64,
    pub y: f64,
    /// What the site keeps for this tab only. `None` when it is too much to be kept here.
    pub storage: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(delays: Delays, seconds: u64, is_last_left: bool, deepest: Step) -> Step {
        delays.step_after(Duration::from_secs(seconds), is_last_left, deepest)
    }

    #[test]
    fn a_page_that_can_come_back_is_closed_without_being_stopped() {
        let balanced = Delays::of(MemorySaver::Balanced).unwrap();
        for (seconds, is_last_left, step) in [
            (0, false, Step::Light),
            (59, false, Step::Light),
            (60, false, Step::Closed),
            (119, true, Step::Light),
            (120, true, Step::Closed),
        ] {
            let found = after(balanced, seconds, is_last_left, Step::Closed);
            assert_eq!(found, step, "{seconds} s");
        }
    }

    #[test]
    fn a_shortage_only_brings_the_end_of_a_page_that_can_come_back() {
        for mode in [MemorySaver::Economical, MemorySaver::Balanced] {
            let usual = Delays::of(mode).unwrap();
            let short = usual.when_short();
            for seconds in [0, 9, 10, 59, 60, 299, 300, 9000] {
                for is_last_left in [false, true] {
                    for deepest in [Step::Awake, Step::Light, Step::Suspended] {
                        let steps = [usual, short]
                            .map(|delays| after(delays, seconds, is_last_left, deepest));
                        assert_eq!(steps[0], steps[1], "{seconds} s, {deepest:?}");
                    }
                }
            }
            assert_eq!(after(short, 9, false, Step::Closed), Step::Light);
            assert_eq!(after(short, 10, false, Step::Closed), Step::Closed);
            assert_eq!(after(short, 59, true, Step::Closed), Step::Light);
            assert_eq!(after(short, 60, true, Step::Closed), Step::Closed);
        }
    }

    #[test]
    fn the_other_pages_go_no_further_than_they_can() {
        let balanced = Delays::of(MemorySaver::Balanced).unwrap();
        for is_last_left in [false, true] {
            let step = |seconds, deepest| after(balanced, seconds, is_last_left, deepest);
            assert_eq!(step(299, Step::Suspended), Step::Light);
            assert_eq!(step(300, Step::Suspended), Step::Suspended);
            assert_eq!(step(9000, Step::Suspended), Step::Suspended);
            assert_eq!(step(9000, Step::Light), Step::Light);
            assert_eq!(step(9000, Step::Awake), Step::Awake);
        }
    }

    #[test]
    fn the_modes() {
        let balanced = Delays::of(MemorySaver::Balanced).unwrap();
        let economical = Delays::of(MemorySaver::Economical).unwrap();
        assert!(economical.suspended < balanced.suspended);
        assert!(economical.last_closed < balanced.last_closed);
        for delays in [balanced, economical] {
            assert!(delays.closed.min(delays.last_closed) >= Duration::from_secs(60));
            assert!((5..=10).contains(&delays.patience().as_secs()));
        }
        assert_eq!(Delays::of(MemorySaver::Off), None);
    }
}
