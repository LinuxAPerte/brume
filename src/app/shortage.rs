//! What the hidden tabs do when the computer has almost no memory left: the heaviest ones give theirs back first, without
//! the minute that they normally have. What keeps the work of the user does not change, see `sleeping`.

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
    time::{Duration, Instant},
};

use super::{
    App,
    tab::{Tab, TabId},
};
use crate::platform::memory;

/// Under this part of free memory, Windows writes more and more of it on the disk, and every program waits.
const SHORT: f64 = 0.10;
/// Where Windows stops doing so.
const ENOUGH: f64 = 0.15;
/// Tabs that are put away before the memory is looked at again.
const AT_ONCE: usize = 3;
/// Time between two questions about the weights, for which every process of the engine works.
const WEIGHED: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Shortage {
    is_here: bool,
    /// They go on when the shortage ends: the scripts of a page are stopped while its picture is taken.
    chosen: HashSet<TabId>,
    /// Memory of each page, by the number of its main frame.
    weights: HashMap<u32, u64>,
    asked: Option<Instant>,
}

struct Candidate {
    id: TabId,
    /// Zero when the engine does not say.
    weight: u64,
    hidden: Duration,
}

impl Shortage {
    /// Whether this tab must give its memory back sooner than usual.
    pub fn hurries(&self, id: TabId) -> bool {
        self.chosen.contains(&id)
    }

    /// This tab was put away, or is in use again.
    pub fn release(&mut self, id: TabId) {
        self.chosen.remove(&id);
    }

    fn look(&mut self, free: Option<f64>) {
        let limit = if self.is_here { ENOUGH } else { SHORT };
        self.is_here = free.is_some_and(|free| free < limit);
    }
}

/// The heaviest ones, then the ones that were left the longest ago.
fn in_order(mut candidates: Vec<Candidate>) -> impl Iterator<Item = TabId> {
    candidates.sort_by_key(|one| std::cmp::Reverse((one.weight, one.hidden)));
    candidates.into_iter().map(|one| one.id)
}

/// The part that a test has written in this file, as a percentage.
fn written_part(file: &Path) -> Option<f64> {
    let percentage: f64 = fs::read_to_string(file).ok()?.trim().parse().ok()?;
    Some(percentage / 100.0)
}

impl App {
    /// Called every few seconds. The memory is not even read when no tab could give some back.
    pub(super) fn look_at_memory(&mut self) {
        let could_go = self.tabs.iter().any(|tab| self.would_go_further(tab));
        if !could_go && !self.shortage.is_here {
            return;
        }
        let file = self.options.memory_file.as_deref();
        let free = file.map_or_else(memory::free_part, written_part);
        self.shortage.look(free);
        if self.shortage.is_here && could_go && !self.waits_for_weights() {
            self.choose_heaviest();
        }
    }

    /// Asks for the weights when they change who goes first. Returns false when there is nothing to wait for.
    fn waits_for_weights(&mut self) -> bool {
        let count = self
            .tabs
            .iter()
            .filter(|tab| self.would_go_further(tab))
            .count();
        let is_known = |time: Instant| time.elapsed() < WEIGHED;
        if count <= AT_ONCE || self.shortage.asked.is_some_and(is_known) {
            return false;
        }
        let Some(environment) = self.engine.environment() else {
            return false;
        };
        // Without an answer, the next look goes on without the weights.
        self.shortage.asked = Some(Instant::now());
        self.shortage.weights.clear();
        let queue = self.queue.clone();
        environment.weigh_pages(move |weights| {
            queue.then(move |app| {
                app.shortage.weights = weights;
                app.let_tabs_sleep();
            });
        });
        true
    }

    fn choose_heaviest(&mut self) {
        let weight = |tab: &Tab| {
            let number = tab.view.as_ref()?.frame_number()?;
            self.shortage.weights.get(&number).copied()
        };
        let hidden = |tab: &Tab| tab.sleep.hidden_since.map(|since| since.elapsed());
        let could_go = self.tabs.iter().filter(|tab| self.would_go_further(tab));
        let (going, others): (Vec<_>, Vec<_>) =
            could_go.partition(|tab| self.shortage.hurries(tab.id));
        let candidates = others.into_iter().map(|tab| Candidate {
            id: tab.id,
            weight: weight(tab).unwrap_or_default(),
            hidden: hidden(tab).unwrap_or_default(),
        });
        let mut chosen: HashSet<_> = going.into_iter().map(|tab| tab.id).collect();
        let free = AT_ONCE.saturating_sub(chosen.len());
        chosen.extend(in_order(candidates.collect()).take(free));
        self.shortage.chosen = chosen;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heaviest_tabs_go_first() {
        let candidate = |id, weight, seconds| Candidate {
            id,
            weight,
            hidden: Duration::from_secs(seconds),
        };
        let all = vec![
            candidate(1, 50, 90),
            candidate(2, 400, 12),
            candidate(3, 0, 20),
            candidate(4, 0, 300),
            candidate(5, 90, 15),
        ];
        assert_eq!(in_order(all).collect::<Vec<_>>(), [2, 5, 1, 4, 3]);
        // On Linux, nothing says which process holds which page.
        let unknown = vec![candidate(1, 0, 20), candidate(2, 0, 300)];
        assert_eq!(in_order(unknown).collect::<Vec<_>>(), [2, 1]);
    }

    #[test]
    fn the_shortage_ends_a_little_higher_than_it_begins() {
        let mut shortage = Shortage::default();
        for (free, is_here) in [
            (None, false),
            (Some(0.12), false),
            (Some(0.09), true),
            (Some(0.12), true),
            (Some(0.16), false),
            (Some(0.12), false),
            (Some(0.0), true),
            (None, false),
        ] {
            shortage.look(free);
            assert_eq!(shortage.is_here, is_here, "{free:?}");
        }
    }
}
