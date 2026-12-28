//! What the column of the simple style asks for, in the words of the page. `bars/simple` draws it.

use serde_json::json;

use crate::{interface::Interface, scene::Id};

/// What can be used there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Column {
    /// Finds a tab by its name.
    Find,
    /// Shows every tab.
    Overview,
    /// A pinned site.
    Pin(u32),
    /// The name of a group of tabs, which folds it.
    Group(u32),
    /// What Brume says about the groups that it could make. The next ones make them, or refuse them.
    Offer,
    Tidy,
    Leave,
    /// Opens again the tab that was just closed. The bar can have it too, like the next one.
    Reopen,
    Bookmarks,
    Settings,
    /// Opens again a group of the last time, by its place among them, from a new tab.
    Resume(usize),
}

impl Interface {
    pub(crate) fn use_column(&mut self, part: Column) {
        let run = |action: &str| json!({ "cmd": "run", "action": action });
        let open = |panel: &str| json!({ "cmd": "open", "panel": panel });
        let group = |action: &str| json!({ "cmd": "group", "action": action });
        let command = match part {
            Column::Find => open("palette"),
            Column::Overview => open("overview"),
            Column::Bookmarks => open("bookmarks"),
            Column::Reopen => run("reopen-tab"),
            Column::Settings => run("settings"),
            Column::Pin(id) => json!({ "cmd": "group", "action": "open-pin", "id": id }),
            Column::Group(id) => {
                let mut groups = self.state.tabs.groups.iter();
                let is_folded = groups.any(|group| group.id == id && group.is_folded);
                json!({ "cmd": "group", "action": "fold", "id": id, "folded": !is_folded })
            }
            Column::Resume(index) => {
                json!({ "cmd": "group", "action": "resume", "index": index })
            }
            Column::Offer => return,
            Column::Tidy => group("tidy"),
            Column::Leave => group("leave"),
        };
        self.send(command);
    }

    pub(crate) fn open_group(&mut self, id: u32) {
        self.send(json!({ "cmd": "group", "action": "fold", "id": id, "folded": false }));
        let tabs: Vec<u32> = (self.state.tabs.in_group(Some(id)))
            .map(|tab| tab.id)
            .collect();
        let is_there = self.state.tabs.active.is_some_and(|id| tabs.contains(&id));
        if let (Some(id), false) = (tabs.first(), is_there) {
            self.send(json!({ "cmd": "select-tab", "id": id }));
        }
    }

    /// The mouse is over the list of the tabs, which the wheel moves.
    pub(crate) fn is_on_tabs(&self) -> bool {
        match self.view.hover {
            Some(Id::Tab(_) | Id::CloseTab(_) | Id::MuteTab(_)) => true,
            Some(Id::Column(Column::Group(_))) => true,
            // The button is the last line of the list.
            Some(Id::NewTab) => self.state.settings.is_simple(),
            _ => false,
        }
    }

    /// The site stays pinned.
    pub(crate) fn close_pin(&mut self, pin: u32) {
        if let Some(tab) = self.state.tabs.of_pin(pin) {
            self.send(json!({ "cmd": "close-tab", "id": tab.id }));
        }
    }

    /// The page of the interface has the card of a group. Returns false for what has none.
    pub(crate) fn open_card(&mut self, x: i32, y: i32) -> bool {
        if !self.state.settings.is_simple() {
            return false;
        }
        let Some(id) = self.view.hover else {
            return false;
        };
        let logical = |length: i32| f64::from(length) / self.units.scale;
        let (x, y) = (logical(x), logical(y));
        let Id::Column(Column::Group(group)) = id else {
            return false;
        };
        let data = json!({ "group": group, "x": x, "y": y });
        self.send(json!({ "cmd": "open", "panel": "group-edit", "data": data }));
        true
    }
}
