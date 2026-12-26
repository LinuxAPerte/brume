//! Links that the user opens in a tab. Behind the page on screen, they load at once, except in the economical mode: nothing is then
//! asked to any site until the user chooses them, because even a question about the title could use up an
//! address that only works once.

use url::Url;

use super::{
    App,
    opening::{Pending, Target},
    questions::origin_of,
    sleep::Step,
    tab::{Tab, TabId},
};
use crate::{
    privacy::{blocker::Link, site::site_of},
    storage::settings::MemorySaver,
};

/// Whether a site must not receive the cookies that it keeps for its own links: the engine compares the same
/// things. `from` holds the link.
pub(super) fn is_foreign(from: &str, address: &str) -> bool {
    let site = |address: &str| {
        let url = Url::parse(address).ok()?;
        matches!(url.scheme(), "http" | "https").then_some(())?;
        Some((url.scheme().to_owned(), site_of(&url)?))
    };
    site(address).is_some_and(|address| site(from) != Some(address))
}

impl Tab {
    /// The page is not loaded yet: it waits for the user to choose the tab.
    pub fn is_waiting(&self) -> bool {
        matches!(self.pending, Some(Pending::Open))
            && self.view.is_none()
            && self.early.is_needed()
            && !self.loading
            && self.sleep.step != Step::Closed
            // A page that comes back after its view was closed.
            && self.sleep.place.is_none()
    }
}

impl App {
    /// The user pressed a link to open it in a tab. The scripts of its page did not take the press.
    pub(super) fn follow_link(&mut self, link: Link) {
        let Ok(url) = Url::parse(&link.address) else {
            return;
        };
        if !matches!(url.scheme(), "http" | "https") {
            return;
        }
        // The number of a tab that has just arrived is not known yet.
        let known = self.tab_of(link.tab);
        let is_bubble = |tab: &Tab| tab.bubble.is_some();
        let is_from_bubble = known.map_or_else(
            || {
                self.tabs
                    .iter()
                    .chain(&self.downloads.parked)
                    .any(is_bubble)
            },
            is_bubble,
        );
        // It would carry something out of the bubble.
        if is_from_bubble {
            return self.toast("bubble-link");
        }
        let opener = known.map(|tab| tab.id).or(self.tabs.active_id());
        let page = opener.and_then(|id| self.tabs.get(id));
        let from = link
            .from
            .or_else(|| page.map(|page| page.shown_url().to_owned()));
        let mut target = self.chosen(&url);
        // The page wrote this address.
        target.asked = None;
        target.is_foreign = is_foreign(&from.unwrap_or_default(), &target.url);
        if link.is_in_front {
            self.open_in_front(opener, target);
        } else {
            self.open_behind(opener, target, Some(link.text));
        }
    }

    pub(super) fn open_in_front(&mut self, opener: Option<TabId>, target: Target) {
        let id = self.add_page(opener).id;
        self.load(id, target);
        self.select_tab(id);
    }

    /// `text` is the one of the link.
    pub(super) fn open_behind(
        &mut self,
        opener: Option<TabId>,
        target: Target,
        text: Option<String>,
    ) {
        let text = text.unwrap_or_default();
        let mut title = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if let (true, Some(private)) = (title.is_empty(), &self.private) {
            title = private
                .history
                .title_of(&target.url)
                .unwrap_or_default()
                .into();
        }
        if self.settings.memory_saver != MemorySaver::Economical {
            let tab = self.add_page(opener);
            tab.title = title;
            let id = tab.id;
            return self.load(id, target);
        }
        let origin = origin_of(&target.url);
        let has_same_icon = |tab: &&Tab| tab.icon.is_some() && origin_of(tab.shown_url()) == origin;
        let twin = self.tabs.iter().find(has_same_icon).map(|tab| tab.id);
        let id = self.add_page(opener).id;
        let icon = self.icons.guess(id, twin, &target.url);
        if target.asked.is_some() {
            self.policy.choose(id, &target.url);
        }
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.title = title;
            tab.icon = icon;
            tab.target = Some(target);
            tab.pending = Some(Pending::Open);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{sleep::Place, tab::Kind};

    #[test]
    fn only_the_links_of_a_site_receive_what_it_keeps_for_them() {
        let shop = "https://example.com/basket";
        assert!(!is_foreign("https://www.example.com", shop));
        // The engine calls "null" the origin of a page that belongs to no site.
        for from in ["https://ads.test/", "http://example.com/", "null", ""] {
            assert!(is_foreign(from, shop), "{from}");
        }
        // It could not open a file from the empty page of a view.
        assert!(!is_foreign("file:///a.html", "file:///b.html"));
    }

    #[test]
    fn a_page_that_comes_back_does_not_wait_and_keeps_its_icon() {
        let mut tab = Tab::new(1, Kind::Page);
        tab.pending = Some(Pending::Open);
        assert!(tab.is_waiting());
        tab.sleep.place = Some(Place {
            url: String::new(),
            x: 0.0,
            y: 0.0,
            storage: None,
        });
        assert!(!tab.is_waiting());
    }
}
