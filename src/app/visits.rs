//! Going back and forward in a tab. The engine forgets the pages of a view that was closed to save memory:
//! Brume then keeps their addresses, and opens them again when the user goes back to them.

use serde_json::json;
use url::Url;

use super::{
    App,
    opening::{Problem, Target},
    tab::{Kind, Tab, TabId},
};
use crate::engine::view::Visits;

/// The engine keeps as many of them.
const MAX_VISITS: usize = 50;

/// Pages around those that the engine knows, from the oldest to the newest.
#[derive(Debug, Default, PartialEq)]
pub struct Around {
    before: Vec<String>,
    after: Vec<String>,
    engine_goes_back: bool,
    engine_goes_forward: bool,
}

impl Around {
    /// The user can go this way in the view itself.
    pub fn engine_can_go(&self, is_back: bool) -> bool {
        if is_back {
            self.engine_goes_back
        } else {
            self.engine_goes_forward
        }
    }

    /// Adds the pages of a view that is about to be closed, and returns the address `step` pages away
    /// from the current one.
    fn close(&mut self, visits: Visits, step: isize) -> Option<String> {
        let mut all = std::mem::take(&mut self.before);
        let index = (all.len() + visits.current).checked_add_signed(step);
        all.extend(visits.addresses);
        all.append(&mut self.after);
        let index = index.filter(|&index| index < all.len())?;
        self.after = all.split_off(index + 1);
        let address = all.pop();
        // The other ones cannot be opened again.
        let is_web = |address: &String| {
            Url::parse(address).is_ok_and(|url| matches!(url.scheme(), "http" | "https" | "file"))
        };
        all.retain(is_web);
        self.after.retain(is_web);
        self.after.truncate(MAX_VISITS);
        self.before = all.split_off(all.len().saturating_sub(MAX_VISITS));
        address
    }
}

impl Tab {
    pub fn history_changed(&mut self, back: bool, forward: bool) {
        if back && !self.around.engine_goes_back {
            // The page that the view began with was left for another one.
            self.around.after.clear();
        }
        self.around.engine_goes_back = back;
        self.around.engine_goes_forward = forward;
        self.show_history();
    }

    /// Keeps the addresses of a view that is about to be closed.
    pub fn keep_visits(&mut self, visits: Visits) {
        self.around.close(visits, 0);
    }

    pub fn show_history(&mut self) {
        self.can_go_back = self.around.engine_goes_back || !self.around.before.is_empty();
        self.can_go_forward = self.around.engine_goes_forward || !self.around.after.is_empty();
    }

    /// The view that knew them is gone.
    pub fn forget_engine_history(&mut self) {
        self.around.engine_goes_back = false;
        self.around.engine_goes_forward = false;
        self.show_history();
    }
}

impl App {
    pub(super) fn back(&mut self) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        // The warning is not a page: the one before it is still there.
        let covers_page = matches!(tab.problem, Some(Problem::Unencrypted { .. })) && tab.painted;
        if covers_page {
            self.stay_on_page();
        } else {
            self.travel(true);
        }
    }

    pub(super) fn forward(&mut self) {
        self.travel(false);
    }

    /// The settings are a page of the interface, which knows where the user went in them.
    pub(super) fn settings_ways(&mut self, back: bool, forward: bool) {
        for tab in self.tabs.iter_mut() {
            if tab.kind == Kind::Settings {
                (tab.can_go_back, tab.can_go_forward) = (back, forward);
            }
        }
    }

    /// The tab from which the user opened the settings.
    pub(super) fn before_settings(&self, tab: &Tab) -> Option<TabId> {
        let opener = tab.opener.filter(|_| tab.kind == Kind::Settings);
        opener.filter(|&id| self.tabs.get(id).is_some())
    }

    fn travel_in_settings(&mut self, is_back: bool) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let id = tab.id;
        if !is_back || tab.can_go_back {
            self.open_panel_about("travel", &json!({ "isBack": is_back }));
        } else if let Some(from) = self.before_settings(tab) {
            self.select_tab(from);
            self.close_tab(id);
        }
    }

    fn travel(&mut self, is_back: bool) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        if tab.kind == Kind::Settings {
            return self.travel_in_settings(is_back);
        }
        let Some(view) = &tab.view else { return };
        if tab.around.engine_can_go(is_back) {
            return if is_back { view.back() } else { view.forward() };
        }
        let is_possible = if is_back {
            tab.can_go_back
        } else {
            tab.can_go_forward
        };
        if !is_possible {
            return;
        }
        let (id, queue) = (tab.id, self.queue.clone());
        view.visits(move |visits| {
            queue.then(move |app| app.leave_view(id, visits, if is_back { -1 } else { 1 }));
        });
    }

    /// The engine would ask the page before going elsewhere: it is asked here before losing its view.
    fn leave_view(&mut self, id: TabId, visits: Option<Visits>, step: isize) {
        if let (Some(tab), Some(visits)) = (self.tabs.get_mut(id), visits)
            && !tab.is_closing
        {
            tab.way = Some((visits, step));
            self.ask_to_leave(id);
        }
    }

    /// Opens a page that the view does not know, in a new view.
    pub(super) fn open_visit(&mut self, id: TabId, visits: Visits, step: isize) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        tab.is_closing = false;
        let Some(address) = tab.around.close(visits, step) else {
            return;
        };
        self.part_with_view(id, move |app| {
            app.policy.forget(id);
            app.load(id, Target::chosen(address));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visits(names: &[&str], current: usize) -> Visits {
        let addresses = names.iter().map(|name| format!("https://{name}.test/"));
        Visits {
            addresses: addresses.collect(),
            current,
        }
    }

    fn names(addresses: &[String]) -> String {
        addresses.iter().map(|address| &address[8..9]).collect()
    }

    #[test]
    fn the_pages_of_the_closed_views_stay_in_order() {
        let mut around = Around::default();
        let closed = around.close(visits(&["a", "b", "c", "d"], 2), 0);
        assert_eq!(closed.as_deref(), Some("https://c.test/"));
        assert_eq!(
            (names(&around.before), names(&around.after)),
            ("ab".into(), "d".into())
        );

        let opened = around.close(visits(&["c"], 0), -1);
        assert_eq!(opened.as_deref(), Some("https://b.test/"));
        assert_eq!(
            (names(&around.before), names(&around.after)),
            ("a".into(), "cd".into())
        );

        let opened = around.close(visits(&["b"], 0), 1);
        assert_eq!(opened.as_deref(), Some("https://c.test/"));
        assert_eq!(
            (names(&around.before), names(&around.after)),
            ("ab".into(), "d".into())
        );
    }

    #[test]
    fn a_page_that_cannot_be_opened_again_is_left_out() {
        let mut around = Around::default();
        let mut seen = visits(&["a", "b", "c"], 2);
        seen.addresses[1] = "about:blank".into();
        around.close(seen, 0);
        assert_eq!(names(&around.before), "a");
    }
}
