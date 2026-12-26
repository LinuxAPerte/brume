//! Files that the engine holds back without saying so, because of a type that Brume does not know.

use std::time::{Duration, Instant};

use super::App;
use crate::engine::downloads::{Download, DownloadState};

/// Time left to the engine to finish a file that it has entirely received. The antivirus reads it
/// meanwhile.
const HELD_DELAY: Duration = Duration::from_secs(15);
pub const HELD_TIMER: usize = 5;
const HELD_INTERVAL: u32 = 5000;

/// When all the bytes of a file arrived.
#[derive(Default)]
pub struct Reception(Option<Instant>);

impl Reception {
    /// State to show: for the engine, a file that it holds back is only running.
    pub fn state(&self, download: &Download) -> DownloadState {
        let is_held = self
            .0
            .is_some_and(|received| received.elapsed() >= HELD_DELAY);
        match download.state() {
            DownloadState::Running if is_held => DownloadState::Held,
            state => state,
        }
    }
}

impl App {
    pub(super) fn start_held_timer(&self) {
        self.window.set_timer(HELD_TIMER, HELD_INTERVAL);
    }

    /// Starts the clock of the files that have just been received: the engine does not always say so.
    /// Without an announced size, nothing tells a file that is held back from a server that is slow.
    pub(super) fn look_for_held_files(&mut self) {
        let mut running = self
            .downloads
            .items
            .iter_mut()
            .filter(|item| item.is_running())
            .peekable();
        if running.peek().is_none() {
            return self.window.stop_timer(HELD_TIMER);
        }
        for item in running {
            if item.download.total() == Some(item.download.received()) {
                item.reception.0.get_or_insert_with(Instant::now);
            }
        }
    }
}
