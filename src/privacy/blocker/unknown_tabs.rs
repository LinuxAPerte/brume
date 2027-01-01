//! What comes from a tab that is not linked yet with one of ours, see `Message::Tabs`.

use serde_json::json;

use super::{Blocked, Blocker, TypedFrame};

/// Linking a tab takes a few milliseconds, during which few requests can be blocked.
const MAX_WAITING: usize = 500;
/// The views usually agree with the tabs of the extension after one or two searches.
const MAX_SEARCHES: u32 = 50;

impl Blocker {
    /// Keeps a request until its tab is known.
    pub fn wait_for_tab(&mut self, request: Blocked) {
        if self.waiting.len() < MAX_WAITING {
            self.waiting.push(request);
        }
    }

    pub fn may_look_again(&self) -> bool {
        self.searches < MAX_SEARCHES
    }

    pub fn take_waiting(&mut self) -> Vec<Blocked> {
        std::mem::take(&mut self.waiting)
    }

    /// The user types in a tab that is not known yet.
    pub fn keep_typed(&mut self, tab: i64, frame: TypedFrame) {
        let is_same = |known: &(i64, TypedFrame)| known.0 == tab && known.1.frame == frame.frame;
        self.typed.retain(|known| !is_same(known));
        if self.typed.len() < MAX_WAITING {
            self.typed.push((tab, frame));
        }
        self.look_for_tabs();
    }

    pub fn take_typed(&mut self) -> Vec<(i64, TypedFrame)> {
        std::mem::take(&mut self.typed)
    }

    /// The user does something in a tab that is not known yet.
    pub fn keep_worked(&mut self, tab: i64, frame: i64, is_written: bool) {
        if self.worked.len() < MAX_WAITING {
            self.worked.push((tab, frame, is_written));
        }
        self.look_for_tabs();
    }

    pub fn has_text_of_unknown_tab(&self) -> bool {
        self.worked.iter().any(|(.., is_written)| *is_written)
    }

    pub fn take_worked(&mut self) -> Vec<(i64, i64, bool)> {
        std::mem::take(&mut self.worked)
    }

    /// Asks for the identifiers of the open tabs, to link them with ours.
    pub fn look_for_tabs(&mut self) {
        self.searches = 0;
        self.look_again();
    }

    /// Asks once more, unless that is useless.
    pub fn look_again(&mut self) {
        self.searches += 1;
        self.post(&json!({ "op": "tabs" }));
    }
}
