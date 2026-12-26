//! What helps with many tabs, in the simple style: groups for the tabs of one site, and the tab where a page is already open.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use url::Url;

use super::{
    App,
    tab::{Kind, Tab, TabId},
};
use crate::{privacy::site::site_of, storage::settings::Style};

/// Fewer loose tabs can be seen at once.
const MANY: usize = 20;
/// Fewer tabs do not make a group.
const ENOUGH: usize = 3;

impl App {
    fn is_loose(&self, tab: &Tab) -> bool {
        tab.kind == Kind::Page
            && tab.group.is_none()
            && tab.pin.is_none()
            && tab.bubble.is_none()
            && !self.veils(tab)
    }

    /// The groups that could be made, by the name of their site.
    fn possible_groups(&self) -> BTreeMap<String, Vec<TabId>> {
        let loose: Vec<_> = self.tabs.iter().filter(|tab| self.is_loose(tab)).collect();
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        if self.settings.offer_groups && loose.len() > MANY.max(self.loose_refused * 3 / 2) {
            for tab in loose {
                if let Some(site) = Url::parse(tab.shown_url())
                    .ok()
                    .and_then(|url| site_of(&url))
                {
                    groups.entry(site).or_default().push(tab.id);
                }
            }
        }
        groups.retain(|_, tabs| tabs.len() >= ENOUGH);
        groups
    }

    /// How many tabs would go in how many groups.
    pub(super) fn possible_groups_state(&self) -> Value {
        let groups = self.possible_groups();
        if groups.is_empty() || self.settings.style != Style::Simple {
            return Value::Null;
        }
        json!({ "groups": groups.len(), "tabs": groups.values().map(Vec::len).sum::<usize>() })
    }

    pub(super) fn make_possible_groups(&mut self) {
        for (site, tabs) in self.possible_groups() {
            let group = self.tabs.new_group(tabs[0], &site);
            for &tab in &tabs[1..] {
                self.tabs.put_in(tab, Some(group));
            }
            self.tabs.fold_group(group, true);
        }
    }

    /// The offer comes back when there are many more tabs.
    pub(super) fn refuse_possible_groups(&mut self) {
        self.loose_refused = self.tabs.iter().filter(|tab| self.is_loose(tab)).count();
    }

    /// The other tab where this page already is.
    pub(super) fn where_it_is_open(&self, url: &Url) -> Option<TabId> {
        if !self.settings.offer_open_tab || self.settings.style != Style::Simple {
            return None;
        }
        let wanted = self.chosen(url).url;
        let active = self.tabs.active_id();
        let is_same = |tab: &&Tab| {
            tab.kind == Kind::Page
                && Some(tab.id) != active
                && tab.bubble.is_none()
                && tab.shown_url() == wanted
                && !self.veils(tab)
        };
        self.tabs.iter().find(is_same).map(|tab| tab.id)
    }
}
