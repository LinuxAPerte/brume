//! Bookmarks: added, read from a file and written to one, in the format of every browser.

use serde::Deserialize;

use super::App;
use crate::{
    platform::dialogs::{self, FileDialog},
    storage::{bookmarks::Bookmark, bookmarks_html},
};

/// What is moved in the bar of the bookmarks.
#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum BarCommand {
    /// Puts them before another one, or at the end.
    Place {
        ids: Vec<u32>,
        before: Option<u32>,
        folder: Option<String>,
    },
    /// A link of a page. One that is already a bookmark only moves.
    Drop {
        title: String,
        url: String,
        before: Option<u32>,
        folder: String,
    },
}

impl App {
    pub(super) fn run_bookmark_bar(&mut self, command: BarCommand) {
        match command {
            BarCommand::Place {
                ids,
                before,
                folder,
            } => self.bookmarks.place(&ids, before, folder.as_deref()),
            BarCommand::Drop {
                title,
                url,
                before,
                folder,
            } => {
                let mut known = self.bookmarks.find(&url).map(|bookmark| bookmark.id);
                let mut parts = url.splitn(2, ':');
                // A page chooses the address: never a file of the computer.
                if known.is_none() && matches!(parts.next(), Some("http" | "https")) {
                    known = self.bookmarks.add(&title, &url, &folder);
                }
                let Some(id) = known else {
                    return self.toast("bookmark-refused");
                };
                self.bookmarks.place(&[id], before, Some(&folder));
            }
        }
        self.save_bookmarks();
    }

    /// The address of this bookmark is gone, unless another one has it.
    pub(super) fn forget_icon(&self, former: Option<Bookmark>) {
        if let Some(Bookmark { url, .. }) = former
            && self.bookmarks.find(&url).is_none()
        {
            self.icons.forget(&url);
        }
    }

    pub(super) fn add_bookmark(&mut self, title: &str, url: &str, folder: &str) {
        if self.bookmarks.add(title, url, folder).is_none() {
            return self.toast("bookmark-refused");
        }
        if let Some(tab) = self.tabs.active().filter(|tab| tab.shown_url() == url) {
            self.icons.keep(tab.id, url);
        }
        self.save_bookmarks();
    }

    pub(super) fn edit_bookmark(&mut self, id: u32, title: &str, url: &str, folder: &str) {
        let mut all = self.bookmarks.items().iter();
        let former = all.find(|bookmark| bookmark.id == id).cloned();
        if self.bookmarks.edit(id, title, url, folder) {
            self.forget_icon(former);
            self.save_bookmarks();
        } else {
            self.toast("bookmark-refused");
        }
    }

    pub(super) fn import_bookmarks(&mut self) {
        let remote = self.queue.remote();
        dialogs::ask(&self.window, FileDialog::OpenHtml, move |path| {
            let Some(path) = path else { return };
            let read = std::fs::read(path)
                .and_then(|text| bookmarks_html::import(&String::from_utf8_lossy(&text)));
            remote.run(move |app| match read {
                Ok(imported) => {
                    let added = app.bookmarks.merge(imported).len();
                    app.save_bookmarks();
                    app.toast_count("bookmarks-imported", added);
                }
                Err(_) => app.toast("bookmarks-unreadable"),
            });
        });
    }

    pub(super) fn export_bookmarks(&mut self) {
        let html = bookmarks_html::export(self.bookmarks.items());
        let count = self.bookmarks.items().len();
        let remote = self.queue.remote();
        let dialog = FileDialog::SaveHtml {
            name: "bookmarks.html".into(),
        };
        dialogs::ask(&self.window, dialog, move |path| {
            let Some(path) = path else { return };
            let written = std::fs::write(path, html).is_ok();
            remote.run(move |app| {
                if written {
                    app.toast_count("bookmarks-exported", count);
                } else {
                    app.toast("save-failed");
                }
            });
        });
    }
}
