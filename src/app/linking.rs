//! Which tab of Brume is behind each number of the extensions.

use super::{App, tab::Tab};

impl App {
    /// The extension numbers the tabs in its own way. New numbers grow with the order of creation,
    /// which is also the order in which our views are created. Returns false when the tabs must be asked
    /// for again: a view that was just closed can still be listed, and would give its number to another.
    pub(super) fn link_tabs(&mut self, mut ids: Vec<i64>) -> bool {
        #[cfg(windows)]
        if !self.extensions.leave_out_window(&mut ids) && self.blocker.may_look_again() {
            return false;
        }
        // A window that a page opens gets a number, then another one once it is shown.
        for tab in self.downloads.parked.iter_mut().chain(self.tabs.iter_mut()) {
            tab.extension_id = tab.extension_id.filter(|id| ids.contains(id));
        }
        ids.retain(|&id| self.tab_of(id).is_none());
        ids.sort_unstable();
        // The extension still sees the views kept for a download.
        let mut unknown: Vec<_> = self
            .downloads
            .parked
            .iter_mut()
            .chain(self.tabs.iter_mut())
            .filter(|tab| tab.any_view().is_some() && tab.extension_id.is_none())
            .collect();
        if unknown.len() != ids.len() && self.blocker.may_look_again() {
            return false;
        }
        unknown.sort_by_key(|tab| tab.view_order);
        // From the newest, which is still there.
        for (tab, id) in unknown.into_iter().rev().zip(ids.into_iter().rev()) {
            tab.extension_id = Some(id);
            if tab.lists_in_page {
                self.blocker.draw_lists(id, None, true);
            }
        }
        true
    }

    pub(super) fn tab_of(&self, extension_id: i64) -> Option<&Tab> {
        self.tabs
            .iter()
            .chain(&self.downloads.parked)
            .find(|tab| tab.extension_id == Some(extension_id))
    }
}
