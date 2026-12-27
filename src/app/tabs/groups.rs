//! Groups of tabs, and the tabs of the pinned sites. The list keeps the order that is shown: the pinned ones, each
//! group, then the others.

use serde::Serialize;

use super::Tabs;
use crate::app::tab::{Tab, TabId};

pub type GroupId = u32;

/// Number of colours in `ui/css/shared/column.css`.
const COLOURS: u8 = 8;
/// Longer names are cut.
const MAX_NAME: usize = 40;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: GroupId,
    pub name: String,
    pub colour: u8,
    pub is_folded: bool,
}

impl Tabs {
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    fn group_mut(&mut self, id: GroupId) -> Option<&mut Group> {
        self.groups.iter_mut().find(|group| group.id == id)
    }

    /// Puts each tab with the ones of its group, and forgets the groups that are empty.
    pub fn arrange(&mut self) {
        let has_tab = |group: &Group| self.list.iter().any(|tab| tab.group == Some(group.id));
        let mut groups = std::mem::take(&mut self.groups);
        groups.retain(has_tab);
        self.list.sort_by_key(|tab| match (tab.pin, tab.group) {
            (Some(_), _) => 0,
            (None, Some(id)) => 1 + groups.iter().position(|group| group.id == id).unwrap_or(0),
            (None, None) => usize::MAX,
        });
        self.groups = groups;
    }

    /// Moves a tab to the end of a group, or out of every one.
    pub fn put_in(&mut self, id: TabId, group: Option<GroupId>) {
        if group.is_some_and(|group| self.group_mut(group).is_none()) {
            return;
        }
        let Some(from) = self.position(id) else {
            return;
        };
        let mut tab = self.list.remove(from);
        tab.group = group;
        tab.pin = None;
        self.list.push(tab);
        self.arrange();
    }

    /// Makes a group with this tab.
    pub fn new_group(&mut self, id: TabId, name: &str) -> GroupId {
        self.last_group += 1;
        let group = self.last_group;
        self.groups.push(Group {
            id: group,
            name: short(name),
            colour: ((group - 1) % u32::from(COLOURS)) as u8,
            is_folded: false,
        });
        self.put_in(id, Some(group));
        group
    }

    pub fn edit_group(&mut self, id: GroupId, name: &str, colour: u8) {
        if let Some(group) = self.group_mut(id) {
            group.name = short(name);
            group.colour = colour.min(COLOURS - 1);
        }
    }

    pub fn fold_group(&mut self, id: GroupId, is_folded: bool) {
        if let Some(group) = self.group_mut(id) {
            group.is_folded = is_folded;
        }
    }

    /// Its tabs stay open.
    pub fn undo_group(&mut self, id: GroupId) {
        for tab in self.list.iter_mut().filter(|tab| tab.group == Some(id)) {
            tab.group = None;
        }
        self.arrange();
    }

    pub fn in_group(&self, id: GroupId) -> impl Iterator<Item = &Tab> {
        self.list.iter().filter(move |tab| tab.group == Some(id))
    }

    /// Whether the tab has a line of its own: the pinned ones have a tile, and a folded group hides its own. The one in
    /// use is shown next to the label, where nothing moves it.
    fn has_line(&self, tab: &Tab) -> bool {
        let is_folded = |id| {
            self.groups
                .iter()
                .any(|group| group.id == id && group.is_folded)
        };
        tab.pin.is_none() && !tab.group.is_some_and(is_folded)
    }

    /// Moves a tab to a place among the lines that are shown. It goes in the group of the line that it passes.
    pub fn drag(&mut self, id: TabId, index: usize) {
        let lines: Vec<_> = self.list.iter().filter(|tab| self.has_line(tab)).collect();
        let Some(from) = lines.iter().position(|tab| tab.id == id) else {
            return;
        };
        let index = index.min(lines.len() - 1);
        if index == from {
            return;
        }
        let (passed, group) = (lines[index].id, lines[index].group);
        let tab = self.position(id).map(|place| self.list.remove(place));
        let place = self.position(passed);
        if let (Some(mut tab), Some(place)) = (tab, place) {
            tab.group = group;
            self.list.insert(place + usize::from(index > from), tab);
        }
        self.arrange();
    }
}

fn short(name: &str) -> String {
    name.trim().chars().take(MAX_NAME).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tab::Kind;

    fn tabs(count: usize) -> Tabs {
        let mut tabs = Tabs::default();
        for _ in 0..count {
            tabs.add(Kind::Page, None);
        }
        tabs.select(1);
        tabs
    }

    fn order(tabs: &Tabs) -> Vec<TabId> {
        tabs.iter().map(|tab| tab.id).collect()
    }

    #[test]
    fn a_group_keeps_its_tabs_together() {
        let mut tabs = tabs(5);
        let first = tabs.new_group(4, "  Week-end ");
        tabs.put_in(2, Some(first));
        assert_eq!(order(&tabs), [4, 2, 1, 3, 5]);
        let second = tabs.new_group(5, "Festival");
        assert_eq!(order(&tabs), [4, 2, 5, 1, 3]);
        assert_eq!(
            (tabs.groups()[0].name.as_str(), tabs.groups()[1].colour),
            ("Week-end", 1)
        );
        tabs.put_in(5, Some(first));
        assert_eq!(order(&tabs), [4, 2, 5, 1, 3]);
        assert_eq!(tabs.groups().len(), 1, "an empty group is forgotten");
        tabs.put_in(3, Some(second));
        assert_eq!(tabs.get(3).unwrap().group, None, "this group is gone");
        tabs.undo_group(first);
        assert_eq!(order(&tabs), [4, 2, 5, 1, 3]);
        assert!(tabs.groups().is_empty());
    }

    #[test]
    fn a_pinned_tab_comes_first() {
        let mut tabs = tabs(3);
        tabs.new_group(2, "A");
        tabs.get_mut(3).unwrap().pin = Some(1);
        tabs.arrange();
        assert_eq!(order(&tabs), [3, 2, 1]);
        tabs.put_in(3, None);
        assert_eq!(
            (order(&tabs), tabs.get(3).unwrap().pin),
            (vec![2, 1, 3], None)
        );
    }

    #[test]
    fn a_dragged_tab_goes_in_the_group_that_it_passes() {
        let mut tabs = tabs(5);
        let group = tabs.new_group(1, "A");
        tabs.put_in(2, Some(group));
        assert_eq!(order(&tabs), [1, 2, 3, 4, 5]);
        tabs.drag(4, 1);
        assert_eq!(order(&tabs), [1, 4, 2, 3, 5]);
        assert_eq!(tabs.get(4).unwrap().group, Some(group));
        tabs.drag(4, 3);
        assert_eq!(
            (order(&tabs), tabs.get(4).unwrap().group),
            (vec![1, 2, 3, 4, 5], None)
        );
        // The lines of a folded group do not count.
        tabs.fold_group(group, true);
        tabs.drag(5, 0);
        assert_eq!(
            (order(&tabs), tabs.get(5).unwrap().group),
            (vec![1, 2, 5, 3, 4], None)
        );
        tabs.drag(1, 2);
        assert_eq!(order(&tabs), [1, 2, 5, 3, 4]);
    }
}
