//! The groups that the user asked to keep: written when Brume closes, and offered by the next new tab.

use std::{fs, io, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    App,
    opening::Pending,
    sleep::Step,
    tab::{Kind, Tab, TabId},
};
use crate::storage::sealed;

const PURPOSE: &str = "groups";
/// The oldest ones go away.
const MAX_GROUPS: usize = 12;

#[derive(Serialize, Deserialize)]
struct KeptTab {
    url: String,
    title: String,
}

#[derive(Serialize, Deserialize)]
pub struct KeptGroup {
    name: String,
    colour: u8,
    tabs: Vec<KeptTab>,
}

pub fn read(path: &Path) -> io::Result<Vec<KeptGroup>> {
    sealed::read(path, PURPOSE)
}

impl App {
    /// The groups that are open, then the ones that nobody opened again.
    pub(super) fn keep_groups(&mut self) {
        if !self.settings.keep_groups {
            return self.forget_groups();
        }
        // They may not be there yet when Brume closes at once. A file that cannot be read stays as it is.
        let former = self
            .kept_groups
            .take()
            .map_or_else(|| read(&self.paths.groups), Ok);
        let Ok(mut former) = former else { return };
        let is_kept = |tab: &&Tab| {
            tab.kind == Kind::Page
                && tab.url.starts_with("http")
                && tab.bubble.is_none()
                && !self.veils(tab)
        };
        let open = self.tabs.groups().iter().map(|group| KeptGroup {
            name: group.name.clone(),
            colour: group.colour,
            tabs: (self.tabs.in_group(group.id).filter(is_kept))
                .map(|tab| KeptTab {
                    url: tab.shown_url().to_owned(),
                    title: tab.shown_title().to_owned(),
                })
                .collect(),
        });
        let mut groups: Vec<_> = open.filter(|group| !group.tabs.is_empty()).collect();
        groups.append(&mut former);
        groups.truncate(MAX_GROUPS);
        // The window is gone: nobody can be told of a failure.
        let _ = sealed::write_if_possible(&self.paths.groups, PURPOSE, &groups);
    }

    pub(super) fn forget_groups(&mut self) {
        self.kept_groups = Some(Vec::new());
        let removed = fs::remove_file(&self.paths.groups);
        if removed.is_err_and(|error| error.kind() != io::ErrorKind::NotFound) {
            self.toast("save-failed");
        }
    }

    pub(super) fn kept_groups_state(&self) -> Value {
        let groups = self.kept_groups.iter().flatten().map(|group| {
            let seen = group.tabs.iter().filter(|tab| !self.hides_name_of(&tab.url));
            let titles: Vec<_> = seen.take(3).map(|tab| &tab.title).collect();
            json!({ "name": self.name_to_show(&group.name), "colour": group.colour, "count": group.tabs.len(), "titles": titles })
        });
        groups.collect()
    }

    /// Its tabs come back asleep: each page opens when the user goes to it.
    pub(super) fn resume_group(&mut self, index: usize) {
        if let Some(first) = self.bring_group_back(index) {
            self.select_tab(first);
        }
    }

    /// Its tabs come back asleep. Returns the first one.
    pub(super) fn bring_group_back(&mut self, index: usize) -> Option<TabId> {
        let kept = match &mut self.kept_groups {
            Some(groups) if index < groups.len() => groups.remove(index),
            _ => return None,
        };
        let mut first = None;
        for known in kept.tabs {
            let tab = self.tabs.add(Kind::Page, None);
            tab.url = known.url;
            tab.title = known.title;
            // As if its view had just been closed.
            tab.pending = Some(Pending::Open);
            tab.sleep.step = Step::Closed;
            let id = tab.id;
            match first {
                None => {
                    let group = self.tabs.new_group(id, &kept.name);
                    self.tabs.edit_group(group, &kept.name, kept.colour);
                    first = Some((id, group));
                }
                Some((_, group)) => self.tabs.put_in(id, Some(group)),
            }
        }
        first.map(|(id, _)| id)
    }
}
