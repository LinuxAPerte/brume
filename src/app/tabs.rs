//! The list of open tabs, without any drawing.

mod groups;

use std::time::Instant;

pub use groups::{Group, GroupId};

use super::tab::{Kind, Tab, TabId};
use crate::clock;

/// Closed tabs kept in memory: more than what is usually closed in a day.
const MAX_CLOSED: usize = 200;

/// What is needed to open a closed tab again, and to find it in a list.
#[derive(Debug, Clone, PartialEq)]
pub struct ClosedTab {
    /// The one that the tab had. No other tab ever has it.
    pub id: TabId,
    pub url: String,
    /// Empty when it was not the one of this address.
    pub title: String,
    /// The same for its icon.
    pub has_icon: bool,
    pub index: usize,
    /// Milliseconds since 1970.
    pub time: u64,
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
        let now = Instant::now();
        if self.get(id).is_some() && self.active != Some(id) {
            if let Some(left) = self.active_mut() {
                left.sleep.hidden_since = Some(now);
                left.last_needed = now;
            }
            self.last_left = self.active;
            self.active = Some(id);
        }
        if let Some(tab) = self.active_mut() {
            tab.was_chosen = true;
            tab.last_needed = now;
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
    /// What a pinned tab opens comes after the pins and the groups.
    pub fn position_after(&self, opener: TabId) -> Option<usize> {
        let mut start = self.position(opener)? + 1;
        if self.list[start - 1].pin.is_some() {
            let has_place = |tab: &Tab| tab.pin.is_some() || tab.group.is_some();
            start = self.list.iter().take_while(|tab| has_place(tab)).count();
        }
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
            let url = tab.shown_url();
            // The page on screen, and its name, can be those of another site until this one arrives.
            let is_arrived = tab.url.is_empty() || tab.url == url;
            self.closed.push(ClosedTab {
                id,
                url: url.to_owned(),
                title: if is_arrived { tab.shown_title() } else { "" }.to_owned(),
                has_icon: is_arrived && tab.icon.is_some(),
                index,
                time: clock::milliseconds(),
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

    /// The last one first.
    pub fn closed(&self) -> impl Iterator<Item = &ClosedTab> {
        self.closed.iter().rev()
    }

    pub fn take_closed(&mut self) -> Option<ClosedTab> {
        self.closed.pop()
    }

    pub fn take_closed_tab(&mut self, id: TabId) -> Option<ClosedTab> {
        let index = self.closed.iter().position(|closed| closed.id == id)?;
        Some(self.closed.remove(index))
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
}

#[cfg(test)]
mod tests;
