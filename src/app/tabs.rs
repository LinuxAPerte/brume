//! The list of open tabs, without any drawing.

mod groups;

use std::time::Instant;

pub use groups::{Group, GroupId};

use super::tab::{Kind, Tab, TabId};

/// Tabs kept in memory for "reopen closed tab".
const MAX_CLOSED: usize = 25;

/// What is needed to open a closed tab again.
#[derive(Debug, Clone, PartialEq)]
pub struct ClosedTab {
    pub url: String,
    pub index: usize,
}

#[derive(Default)]
pub struct Tabs {
    list: Vec<Tab>,
    active: Option<TabId>,
    last_left: Option<TabId>,
    next_id: TabId,
    /// Number of views created since the start.
    pub view_count: u32,
    closed: Vec<ClosedTab>,
    groups: Vec<Group>,
    last_group: GroupId,
}

impl Tabs {
    pub fn iter(&self) -> impl Iterator<Item = &Tab> {
        self.list.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Tab> {
        self.list.iter_mut()
    }

    pub fn get(&self, id: TabId) -> Option<&Tab> {
        self.list.iter().find(|tab| tab.id == id)
    }

    pub fn get_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.list.iter_mut().find(|tab| tab.id == id)
    }

    pub fn active(&self) -> Option<&Tab> {
        self.active.and_then(|id| self.get(id))
    }

    pub fn active_mut(&mut self) -> Option<&mut Tab> {
        self.active.and_then(|id| self.get_mut(id))
    }

    pub fn active_id(&self) -> Option<TabId> {
        self.active
    }

    /// Tab that was shown before the active one.
    pub fn last_left(&self) -> Option<TabId> {
        self.last_left
    }

    pub fn select(&mut self, id: TabId) {
        if self.get(id).is_some() && self.active != Some(id) {
            if let Some(left) = self.active_mut() {
                left.sleep.hidden_since = Some(Instant::now());
            }
            self.last_left = self.active;
            self.active = Some(id);
        }
        if let Some(tab) = self.active_mut() {
            tab.was_chosen = true;
            tab.has_news = false;
        }
    }

    pub fn new_id(&mut self) -> TabId {
        self.next_id += 1;
        self.next_id
    }

    /// Adds a tab at `index`, or at the end.
    pub fn add(&mut self, kind: Kind, index: Option<usize>) -> &mut Tab {
        let id = self.new_id();
        let index = index.unwrap_or(self.list.len()).min(self.list.len());
        self.list.insert(index, Tab::new(id, kind));
        &mut self.list[index]
    }

    pub fn position(&self, id: TabId) -> Option<usize> {
        self.list.iter().position(|tab| tab.id == id)
    }

    /// Place for a tab opened by `opener`: after it and the tabs it already opened.
    pub fn position_after(&self, opener: TabId) -> Option<usize> {
        let start = self.position(opener)? + 1;
        let children = self.list[start..]
            .iter()
            .take_while(|tab| tab.opener == Some(opener))
            .count();
        Some(start + children)
    }

    /// Removes a tab and chooses the next active one.
    pub fn close(&mut self, id: TabId) -> Option<Tab> {
        let index = self.position(id)?;
        let tab = self.list.remove(index);
        // A bubble leaves nothing behind.
        if tab.kind == Kind::Page && !tab.shown_url().is_empty() && tab.bubble.is_none() {
            self.closed.push(ClosedTab {
                url: tab.shown_url().to_owned(),
                index,
            });
            if self.closed.len() > MAX_CLOSED {
                self.closed.remove(0);
            }
        }
        if self.active == Some(id) {
            let neighbour = self
                .list
                .get(index)
                .filter(|next| next.opener == tab.opener);
            self.active = neighbour
                .map(|next| next.id)
                .or_else(|| tab.opener.filter(|&opener| self.get(opener).is_some()))
                .or_else(|| {
                    self.list
                        .get(index.min(self.list.len().wrapping_sub(1)))
                        .map(|t| t.id)
                });
        }
        for other in &mut self.list {
            if other.opener == Some(id) {
                other.opener = None;
            }
        }
        self.arrange();
        Some(tab)
    }

    pub fn take_closed(&mut self) -> Option<ClosedTab> {
        self.closed.pop()
    }

    pub fn has_closed(&self) -> bool {
        !self.closed.is_empty()
    }

    /// Moves the selection by `offset`, going round the list.
    pub fn neighbour(&self, offset: isize) -> Option<TabId> {
        let index = self.position(self.active?)? as isize;
        let count = self.list.len() as isize;
        Some(self.list[(index + offset).rem_euclid(count) as usize].id)
    }

    /// Tab at a position counted from 0. Position 8 is the last tab, as in other browsers.
    pub fn at_shortcut(&self, position: u8) -> Option<TabId> {
        let tab = if position == 8 {
            self.list.last()
        } else {
            self.list.get(position as usize)
        };
        tab.map(|tab| tab.id)
    }

    pub fn reorder(&mut self, id: TabId, index: usize) {
        if let Some(from) = self.position(id) {
            let tab = self.list.remove(from);
            self.list.insert(index.min(self.list.len()), tab);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tabs(count: usize) -> Tabs {
        let mut tabs = Tabs::default();
        for number in 0..count {
            let tab = tabs.add(Kind::Page, None);
            tab.url = format!("https://example.com/{number}");
        }
        tabs.select(1);
        tabs
    }

    fn order(tabs: &Tabs) -> Vec<TabId> {
        tabs.iter().map(|tab| tab.id).collect()
    }

    #[test]
    fn closing_selects_the_neighbour() {
        let mut tabs = tabs(3);
        tabs.select(2);
        tabs.close(2);
        assert_eq!(tabs.active_id(), Some(3));
        tabs.close(3);
        assert_eq!(tabs.active_id(), Some(1));
        tabs.close(1);
        assert_eq!(tabs.active_id(), None);
    }

    #[test]
    fn the_last_tab_left_stays_the_same_when_nothing_was_left() {
        let mut tabs = tabs(3);
        let is_hidden = |tabs: &Tabs, id| tabs.get(id).unwrap().sleep.hidden_since.is_some();
        assert_eq!(tabs.last_left(), None);
        tabs.select(2);
        assert_eq!(tabs.last_left(), Some(1));
        assert!(is_hidden(&tabs, 1));
        tabs.select(2);
        assert_eq!(tabs.last_left(), Some(1));
        assert!(!is_hidden(&tabs, 2));
        tabs.close(2);
        tabs.select(3);
        assert_eq!(tabs.last_left(), Some(1));
    }

    #[test]
    fn closing_a_child_goes_back_to_its_opener() {
        let mut tabs = tabs(3);
        let place = tabs.position_after(1);
        let child = tabs.add(Kind::Page, place);
        child.opener = Some(1);
        let child = child.id;
        assert_eq!(order(&tabs), [1, child, 2, 3]);
        assert_eq!(tabs.position_after(1), Some(2));
        tabs.select(child);
        tabs.close(child);
        assert_eq!(tabs.active_id(), Some(1));
    }

    #[test]
    fn closed_tabs_come_back_in_reverse_order() {
        let mut tabs = tabs(3);
        tabs.close(1);
        tabs.close(3);
        assert_eq!(
            tabs.take_closed(),
            Some(ClosedTab {
                url: "https://example.com/2".into(),
                index: 1
            })
        );
        assert_eq!(
            tabs.take_closed(),
            Some(ClosedTab {
                url: "https://example.com/0".into(),
                index: 0
            })
        );
        assert_eq!(tabs.take_closed(), None);
    }

    #[test]
    fn moving_around() {
        let mut tabs = tabs(3);
        assert_eq!(tabs.neighbour(-1), Some(3));
        assert_eq!(tabs.neighbour(1), Some(2));
        assert_eq!(tabs.at_shortcut(1), Some(2));
        assert_eq!(tabs.at_shortcut(8), Some(3));
        assert_eq!(tabs.at_shortcut(5), None);
        tabs.reorder(1, 9);
        assert_eq!(order(&tabs), [2, 3, 1]);
    }
}
