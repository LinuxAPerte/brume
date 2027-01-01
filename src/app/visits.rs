//! Going back and forward in a tab. The engine forgets the pages of a view that was closed to save memory:
//! Brume then keeps their addresses, and opens them again when the user goes back to them.

use serde::Deserialize;
use serde_json::json;
use url::Url;

use super::{
    App,
    opening::{Problem, Target},
    state::without_credentials,
    tab::{Kind, Tab, TabId},
};
use crate::{
    engine::view::{View, Visit, Visits},
    privacy::blocker::Link,
};

/// The engine keeps as many of them.
const MAX_VISITS: usize = 50;
/// In the menu of the two buttons, the nearest first.
const MAX_SHOWN: usize = 12;

#[derive(Debug, Deserialize)]
#[serde(
    tag = "cmd",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum VisitCommand {
    /// The pages of the settings that the user can go back to, or forward.
    SettingsWays { back: bool, forward: bool },
    /// Shows the pages behind one of the two buttons.
    ListVisits { is_back: bool },
    /// A link was dropped on the tabs. A page can write what it gives: nothing more is trusted than in its links.
    DropLink { address: String, text: String },
    /// Goes `step` pages away, back when it is negative.
    GoToVisit { step: isize },
}

/// Pages around those that the engine knows, from the oldest to the newest.
#[derive(Debug, Default, PartialEq)]
pub struct Around {
    before: Vec<Visit>,
    after: Vec<Visit>,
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
        all.extend(visits.pages);
        all.append(&mut self.after);
        let index = index.filter(|&index| index < all.len())?;
        self.after = all.split_off(index + 1);
        let address = all.pop().map(|page| page.address);
        // The other ones cannot be opened again.
        let is_web = |page: &Visit| {
            Url::parse(&page.address)
                .is_ok_and(|url| matches!(url.scheme(), "http" | "https" | "file"))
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
    /// A warning is not a page: the one before it is still there, unless the warning is about this one.
    pub(super) fn covers_page(&self, tab: &Tab) -> bool {
        let Some(Problem::Unencrypted { address } | Problem::Phishing { address }) = &tab.problem
        else {
            return false;
        };
        let shown = tab.view.as_ref().and_then(View::url);
        tab.painted && shown.is_some_and(|shown| shown != *address)
    }

    pub(super) fn back(&mut self) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        if self.covers_page(tab) {
            self.stay_on_page();
        } else {
            self.travel(true);
        }
    }

    pub(super) fn forward(&mut self) {
        self.travel(false);
    }

    pub(super) fn apply_visit(&mut self, command: VisitCommand) {
        match command {
            VisitCommand::SettingsWays { back, forward } => self.settings_ways(back, forward),
            VisitCommand::ListVisits { is_back } => {
                self.with_visits(move |app, id, visits| app.show_visits(id, &visits, is_back));
            }
            VisitCommand::DropLink { address, text } => {
                let page = self.tabs.active().and_then(|tab| tab.extension_id);
                self.follow_link(Link {
                    tab: page.unwrap_or_default(),
                    address,
                    text,
                    from: None,
                    is_in_front: true,
                });
            }
            VisitCommand::GoToVisit { step } => {
                self.with_visits(move |app, id, visits| app.go_to_visit(id, visits, step));
            }
        }
    }

    /// Asks the engine for the pages of the active tab.
    fn with_visits(&self, then: impl FnOnce(&mut Self, TabId, Visits) + 'static) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        // The button of a warning goes back to the page that it covers.
        let view = tab.view.as_ref().filter(|_| !self.covers_page(tab));
        let (Some(view), id, queue) = (view, tab.id, self.queue.clone()) else {
            return;
        };
        view.visits(move |visits| {
            if let Some(visits) = visits {
                queue.then(move |app| then(app, id, visits));
            }
        });
    }

    fn show_visits(&mut self, id: TabId, visits: &Visits, is_back: bool) {
        let Some(tab) = self.tabs.active().filter(|tab| tab.id == id) else {
            return;
        };
        let around = &tab.around;
        let (before, after) = visits
            .pages
            .split_at(visits.current.min(visits.pages.len()));
        // The nearest first.
        let nearest: Vec<_> = if is_back {
            let known = before.iter().rev();
            known.chain(around.before.iter().rev()).collect()
        } else {
            after.iter().skip(1).chain(&around.after).collect()
        };
        let pages: Vec<_> = (1isize..)
            .zip(nearest)
            // A shared screen would show the name of a site that the user hides.
            .filter(|(_, page)| !self.hides_name_of(&page.address))
            .take(MAX_SHOWN)
            .map(|(step, page)| {
                json!({
                    "title": page.title,
                    "address": without_credentials(&page.address),
                    "step": if is_back { -step } else { step },
                })
            })
            .collect();
        if !pages.is_empty() {
            self.open_panel_about("visits", &json!({ "isBack": is_back, "pages": pages }));
        }
    }

    fn go_to_visit(&mut self, id: TabId, visits: Visits, step: isize) {
        let index = visits.current.checked_add_signed(step);
        if index.is_none_or(|index| index >= visits.pages.len()) {
            return self.leave_view(id, Some(visits), step);
        }
        if let Some(view) = self.tabs.get(id).and_then(|tab| tab.view.as_ref()) {
            view.go(step);
        }
    }

    /// The settings are a page of the interface, which knows where the user went in them.
    fn settings_ways(&mut self, back: bool, forward: bool) {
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
            self.policy.release(tab.id);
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
        let pages = names.iter().map(|name| Visit {
            address: format!("https://{name}.test/"),
            title: String::new(),
        });
        Visits {
            pages: pages.collect(),
            current,
        }
    }

    fn names(pages: &[Visit]) -> String {
        pages.iter().map(|page| &page.address[8..9]).collect()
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
        seen.pages[1].address = "about:blank".into();
        around.close(seen, 0);
        assert_eq!(names(&around.before), "a");
    }
}
