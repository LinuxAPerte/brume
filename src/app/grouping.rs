//! What the user does with the groups of tabs and the pinned sites.

use serde::Deserialize;
use url::Url;

use super::{
    App,
    tab::{Kind, TabId},
    tabs::GroupId,
};

#[derive(Debug, Deserialize)]
#[serde(
    tag = "action",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub(super) enum GroupCommand {
    /// Moves a tab to a group, or out of every one.
    Move {
        tab: TabId,
        group: Option<GroupId>,
    },
    New {
        tab: TabId,
        name: String,
        colour: Option<u8>,
    },
    Edit {
        id: GroupId,
        name: String,
        colour: u8,
    },
    Fold {
        id: GroupId,
        folded: bool,
    },
    /// Its tabs stay open.
    Undo {
        id: GroupId,
    },
    /// Closes its tabs, but this one.
    Close {
        id: GroupId,
        except: Option<TabId>,
    },
    /// Makes groups with the tabs of the same sites.
    Tidy,
    /// The tabs stay as they are.
    Leave,
    /// Opens again a group kept from the last time.
    Resume {
        index: usize,
    },
    /// Opens a new tab in the group.
    Add {
        id: GroupId,
    },
    /// Gives its memory back now, if nothing in it would be lost.
    Sleep {
        tab: TabId,
    },
    Pin {
        tab: TabId,
    },
    Unpin {
        id: u32,
    },
    /// Opens again a tab that was closed, by its former number.
    Reopen {
        id: TabId,
    },
    /// Shows a pinned site, in its tab if there is one.
    OpenPin {
        id: u32,
    },
}

impl App {
    pub(super) fn group_command(&mut self, command: GroupCommand) {
        match command {
            GroupCommand::Move { tab, group } => {
                self.tabs.put_in(tab, group);
                // The user sees where the tab went, and it stays there once they leave it.
                if let Some(group) = group {
                    self.tabs.fold_group(group, false);
                }
            }
            GroupCommand::New { tab, name, colour } => {
                let id = self.tabs.new_group(tab, &name);
                if let Some(colour) = colour {
                    self.tabs.edit_group(id, &name, colour);
                }
            }
            GroupCommand::Edit { id, name, colour } => self.tabs.edit_group(id, &name, colour),
            GroupCommand::Fold { id, folded } => self.tabs.fold_group(id, folded),
            GroupCommand::Undo { id } => self.tabs.undo_group(id),
            GroupCommand::Close { id, except } => {
                let tabs = self.tabs.in_group(id).map(|tab| tab.id);
                let closed: Vec<_> = tabs.filter(|&tab| Some(tab) != except).collect();
                closed.into_iter().for_each(|tab| self.ask_to_close(tab));
            }
            GroupCommand::Tidy => self.make_possible_groups(),
            GroupCommand::Leave => self.refuse_possible_groups(),
            GroupCommand::Resume { index } => self.resume_group(index),
            GroupCommand::Add { id } => {
                self.new_tab();
                if let Some(tab) = self.tabs.active_id() {
                    self.tabs.put_in(tab, Some(id));
                }
            }
            GroupCommand::Sleep { tab } => self.put_to_sleep(tab),
            GroupCommand::Pin { tab } => self.pin_tab(tab),
            GroupCommand::Unpin { id } => {
                self.bookmarks.unpin(id);
                self.save_bookmarks();
            }
            GroupCommand::OpenPin { id } => self.open_pin(id),
            GroupCommand::Reopen { id } => self.reopen_closed(id),
        }
    }

    /// The tab of a site that is no longer pinned has its own line again.
    pub(super) fn free_pins(&mut self) {
        let pins: Vec<_> = self.bookmarks.pinned().map(|pin| pin.id).collect();
        for tab in self.tabs.iter_mut() {
            tab.pin = tab.pin.filter(|pin| pins.contains(pin));
        }
        self.tabs.arrange();
    }

    /// `index` is a place among the tabs that are neither pinned nor in a folded group.
    pub(super) fn move_tab(&mut self, id: TabId, index: usize) {
        self.tabs.drag(id, index);
    }

    /// A pinned site is kept as a bookmark: the user asked for it.
    fn pin_tab(&mut self, id: TabId) {
        let Some(tab) = self.tabs.get(id).filter(|tab| tab.kind == Kind::Page) else {
            return;
        };
        let (url, title) = (tab.shown_url().to_owned(), tab.shown_title().to_owned());
        let known = self.bookmarks.find(&url).map(|bookmark| bookmark.id);
        let Some(bookmark) = known.or_else(|| self.bookmarks.add(&title, &url, "")) else {
            return self.toast("bookmark-refused");
        };
        self.icons.keep(id, &url);
        self.bookmarks.pin(bookmark);
        self.save_bookmarks();
        if self.tabs.iter().all(|tab| tab.pin != Some(bookmark))
            && let Some(tab) = self.tabs.get_mut(id)
        {
            tab.pin = Some(bookmark);
            tab.group = None;
        }
        self.tabs.arrange();
    }

    /// Folds the group of the tab in use, or opens it. Without a group, the tab gets one.
    pub(super) fn turn_group(&mut self) {
        let Some(tab) = self.tabs.active().filter(|tab| tab.pin.is_none()) else {
            return;
        };
        let Some(id) = tab.group else {
            return self.open_panel("new-group");
        };
        let mut groups = self.tabs.groups().iter();
        let is_folded = groups.any(|group| group.id == id && group.is_folded);
        self.tabs.fold_group(id, !is_folded);
    }

    fn open_pin(&mut self, id: u32) {
        let open = self.tabs.iter().find(|tab| tab.pin == Some(id));
        if let Some(tab) = open.map(|tab| tab.id) {
            return self.select_tab(tab);
        }
        let address = self.bookmarks.pinned().find(|bookmark| bookmark.id == id);
        let url = address.and_then(|bookmark| Url::parse(&bookmark.url).ok());
        let Some(url) = url else { return };
        let tab = self.tabs.add(Kind::Page, None);
        tab.pin = Some(id);
        let tab = tab.id;
        self.tabs.arrange();
        self.open(tab, &url);
        self.select_tab(tab);
    }
}
