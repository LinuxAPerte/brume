//! Tells an engine that stops once in a while from an engine that cannot work.

use std::time::{Duration, Instant};

/// Crashes in a row after which the engine is not started again.
const LIMIT: u32 = 3;
/// An engine that cannot work stops again as soon as its tabs are loaded, so in seconds. After this
/// time, it is another problem: crashes far apart must not add up while the browser stays open.
const STABLE: Duration = Duration::from_secs(600);

/// Time without a crash after which views are prepared again.
const CALM: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Crashes {
    count: u32,
    last: Option<Instant>,
}

impl Crashes {
    /// The engine stopped a moment ago: it is not asked for anything that can wait.
    pub fn is_recent(&self, now: Instant) -> bool {
        self.last.is_some_and(|last| now - last < CALM)
    }

    /// Counts one more crash. Returns `false` when it is no use starting the engine again.
    pub fn may_restart(&mut self, now: Instant) -> bool {
        if self.last.is_some_and(|last| now - last >= STABLE) {
            self.count = 0;
        }
        self.last = Some(now);
        self.count += 1;
        self.count <= LIMIT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_close_crashes_add_up() {
        let mut crashes = Crashes::default();
        let mut now = Instant::now();
        let mut after = |seconds| {
            now += Duration::from_secs(seconds);
            crashes.may_restart(now)
        };
        assert_eq!([0, 5, 5, 5].map(&mut after), [true, true, true, false]);
        assert_eq!([600; 6].map(&mut after), [true; 6]);
        assert_eq!([5, 599, 5].map(&mut after), [true, true, false]);
        assert!(crashes.is_recent(now + Duration::from_secs(59)));
        assert!(!crashes.is_recent(now + Duration::from_secs(60)));
        assert!(!Crashes::default().is_recent(now));
    }
}
