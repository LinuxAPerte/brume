//! The download of the lists.

use std::collections::HashMap;

use serde_json::json;

use super::{Blocker, Phase, lists};
use crate::privacy::phishing;

impl Blocker {
    pub fn update_if_due(&mut self, hides_banners: bool) {
        if lists::is_due(self.updated) {
            return self.update(hides_banners);
        }
        let mut due = Vec::new();
        if phishing::is_due(&self.folder) {
            due.push(&lists::PHISHING);
        }
        if hides_banners && !lists::has(&self.folder, &lists::BANNERS) {
            due.push(&lists::BANNERS);
        }
        if !due.is_empty() {
            self.download(&due);
        }
    }

    /// Downloads the lists again.
    pub fn update(&mut self, hides_banners: bool) {
        let mut all: Vec<_> = lists::LISTS.iter().chain([&lists::PHISHING]).collect();
        if hides_banners {
            all.push(&lists::BANNERS);
        }
        self.download(&all);
    }

    /// Tells whether the list of the banners must go away now. `end_update` then ends this.
    pub fn begin_removal(&mut self) -> bool {
        let may_begin = !self.updating && self.phase == Phase::Ready;
        self.updating |= may_begin && lists::has(&self.folder, &lists::BANNERS);
        may_begin && self.updating
    }

    fn download(&mut self, lists: &[&lists::List]) {
        if self.updating || self.phase != Phase::Ready {
            return;
        }
        self.updating = true;
        self.received.clear();
        self.post(&json!({ "op": "update", "lists": lists }));
    }

    pub fn receive(&mut self, name: String, text: String) {
        if self.updating {
            self.received.insert(name, text);
        }
    }

    /// Ends the download and returns the lists to install, if there is something new.
    pub fn end_download(&mut self, failed: usize) -> Option<HashMap<String, String>> {
        self.update_failed = failed > 0;
        let received = std::mem::take(&mut self.received);
        if received.is_empty() {
            self.updating = false;
            return None;
        }
        Some(received)
    }

    pub fn end_update(&mut self) {
        self.updating = false;
    }
}
