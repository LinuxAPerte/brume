//! Bookmarks, kept in the order chosen by the user.

use std::{collections::HashSet, io, path::Path};

use serde::{Deserialize, Serialize};
use url::Url;

use super::files::{self, ReadError};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: u32,
    pub title: String,
    pub url: String,
    /// Path such as `Travel/Japan`, empty at the top level.
    #[serde(default)]
    pub folder: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Bookmarks {
    items: Vec<Bookmark>,
    /// Addresses of the bookmarks that stay above the tabs, in their order.
    pins: Vec<String>,
    #[serde(skip)]
    revision: u64,
    /// The previous list was set aside, which the user must know.
    #[serde(skip)]
    pub was_damaged: bool,
}

impl Bookmarks {
    /// A list that cannot be understood is set aside. After an error, the file must not be written:
    /// it still holds the bookmarks.
    pub fn load(path: &Path) -> io::Result<Self> {
        let mut bookmarks: Self = match files::read(path) {
            Ok(bookmarks) => bookmarks,
            Err(ReadError::Refused(error)) => return Err(error),
            Err(ReadError::Damaged(_)) => {
                files::set_aside(path)?;
                Self {
                    was_damaged: true,
                    ..Self::default()
                }
            }
        };
        // The file may have been edited by hand: identifiers must stay unique.
        for (index, bookmark) in bookmarks.items.iter_mut().enumerate() {
            bookmark.id = index as u32 + 1;
        }
        bookmarks.items.retain_mut(|bookmark| {
            let url = accepted(&bookmark.url);
            url.map(|url| bookmark.url = url).is_some()
        });
        bookmarks.forget_pins();
        Ok(bookmarks)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        files::write(path, self)
    }

    pub fn items(&self) -> &[Bookmark] {
        &self.items
    }

    /// Changes each time the list does.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn find(&self, url: &str) -> Option<&Bookmark> {
        self.items.iter().find(|bookmark| bookmark.url == url)
    }

    /// Adds a bookmark at the end and returns its id, or `None` for an address that cannot be one.
    pub fn add(&mut self, title: &str, url: &str, folder: &str) -> Option<u32> {
        let id = self.next_id();
        self.add_as(id, title, url, folder)
    }

    fn next_id(&self) -> u32 {
        let ids = self.items.iter().map(|bookmark| bookmark.id);
        ids.max().unwrap_or(0) + 1
    }

    fn add_as(&mut self, id: u32, title: &str, url: &str, folder: &str) -> Option<u32> {
        let url = &accepted(url)?;
        let title = title.trim();
        self.revision += 1;
        self.items.push(Bookmark {
            id,
            title: if title.is_empty() { url } else { title }.to_owned(),
            url: url.to_owned(),
            folder: clean_folder(folder),
        });
        Some(id)
    }

    /// Returns `false` if the bookmark is unknown or the new address is refused.
    pub fn edit(&mut self, id: u32, title: &str, url: &str, folder: &str) -> bool {
        let bookmark = self.items.iter_mut().find(|bookmark| bookmark.id == id);
        let (Some(bookmark), Some(url)) = (bookmark, &accepted(url)) else {
            return false;
        };
        let title = title.trim();
        bookmark.title = if title.is_empty() { url } else { title }.to_owned();
        let former = std::mem::replace(&mut bookmark.url, url.to_owned());
        bookmark.folder = clean_folder(folder);
        for pin in self.pins.iter_mut().filter(|pin| **pin == former) {
            pin.clone_from(url);
        }
        self.forget_pins();
        self.revision += 1;
        true
    }

    pub fn pinned(&self) -> impl Iterator<Item = &Bookmark> {
        self.pins.iter().filter_map(|url| self.find(url))
    }

    pub fn pin(&mut self, id: u32) {
        if self.pinned().all(|bookmark| bookmark.id != id)
            && let Some(bookmark) = self.items.iter().find(|bookmark| bookmark.id == id)
        {
            self.pins.push(bookmark.url.clone());
            self.revision += 1;
        }
    }

    pub fn unpin(&mut self, id: u32) {
        if let Some(bookmark) = self.items.iter().find(|bookmark| bookmark.id == id) {
            self.pins.retain(|url| *url != bookmark.url);
            self.revision += 1;
        }
    }

    /// Only a bookmark can be pinned.
    fn forget_pins(&mut self) {
        let Self { items, pins, .. } = self;
        let mut seen = HashSet::new();
        pins.retain(|url| {
            items.iter().any(|bookmark| bookmark.url == *url) && seen.insert(url.clone())
        });
    }

    pub fn remove(&mut self, id: u32) -> Option<Bookmark> {
        let index = self.items.iter().position(|bookmark| bookmark.id == id)?;
        self.revision += 1;
        let removed = self.items.remove(index);
        self.forget_pins();
        Some(removed)
    }

    /// Moves a bookmark before the one at `index` in the whole list.
    pub fn reorder(&mut self, id: u32, index: usize) {
        if let Some(from) = self.items.iter().position(|bookmark| bookmark.id == id) {
            let bookmark = self.items.remove(from);
            self.items.insert(index.min(self.items.len()), bookmark);
            self.revision += 1;
        }
    }

    /// Puts bookmarks before another one, or at the end, in the order that they already have. With `folder`,
    /// they also go in there.
    pub fn place(&mut self, ids: &[u32], before: Option<u32>, folder: Option<&str>) {
        if before.is_some_and(|id| ids.contains(&id)) {
            return;
        }
        let is_moved = |bookmark: &mut Bookmark| ids.contains(&bookmark.id);
        let mut moved: Vec<_> = self.items.extract_if(.., is_moved).collect();
        if let Some(folder) = folder.map(clean_folder) {
            for bookmark in &mut moved {
                bookmark.folder.clone_from(&folder);
            }
        }
        let place = self
            .items
            .iter()
            .position(|bookmark| Some(bookmark.id) == before)
            .unwrap_or(self.items.len());
        self.items.splice(place..place, moved);
        self.revision += 1;
    }

    /// Adds the bookmarks that are not already there and returns them.
    pub fn merge(&mut self, imported: Vec<Bookmark>) -> &[Bookmark] {
        let key = |url: &str, folder: &str| (url.to_owned(), clean_folder(folder));
        let mut known: HashSet<_> = self
            .items
            .iter()
            .map(|bookmark| key(&bookmark.url, &bookmark.folder))
            .collect();
        let before = self.items.len();
        // Not looked for again for each one: there can be very many.
        let mut id = self.next_id();
        for new in imported {
            if accepted(&new.url).is_some_and(|url| known.insert(key(&url, &new.folder))) {
                self.add_as(id, &new.title, &new.url, &new.folder);
                id += 1;
            }
        }
        &self.items[before..]
    }
}

/// Address to keep. A bookmark holding a script would run it in the current page, and one holding a
/// password would show it.
fn accepted(address: &str) -> Option<String> {
    let mut url = Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https" | "file") {
        return None;
    }
    if url.username().is_empty() && url.password().is_none() {
        return Some(address.to_owned());
    }
    url.set_username("").ok()?;
    url.set_password(None).ok()?;
    Some(url.into())
}

fn clean_folder(folder: &str) -> String {
    folder
        .split('/')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_are_placed_together_and_keep_their_order() {
        let mut bookmarks = Bookmarks::default();
        for (name, folder) in [
            ("a", ""),
            ("b", "Trip"),
            ("c", ""),
            ("d", "Trip"),
            ("e", ""),
        ] {
            bookmarks.add(name, &format!("https://{name}.test/"), folder);
        }
        let order = |bookmarks: &Bookmarks| -> String {
            let titles = bookmarks.items().iter().map(|one| one.title.as_str());
            titles.collect()
        };
        bookmarks.place(&[4, 2], Some(1), None);
        assert_eq!(order(&bookmarks), "bdace");
        bookmarks.place(&[2, 4], None, None);
        assert_eq!(order(&bookmarks), "acebd");
        // On itself, and before one that is gone.
        bookmarks.place(&[1, 3], Some(3), None);
        assert_eq!(order(&bookmarks), "acebd");
        bookmarks.place(&[1], Some(99), None);
        assert_eq!(order(&bookmarks), "cebda");
        bookmarks.place(&[5], Some(3), Some(" Trip / Far "));
        assert_eq!(order(&bookmarks), "ecbda");
        assert_eq!(bookmarks.items()[0].folder, "Trip/Far");
    }

    #[test]
    fn a_pinned_site_follows_its_bookmark() {
        let mut bookmarks = Bookmarks::default();
        let first = bookmarks.add("One", "https://one.example/", "").unwrap();
        let second = bookmarks.add("Two", "https://two.example/", "").unwrap();
        let titles = |bookmarks: &Bookmarks| -> Vec<String> {
            bookmarks.pinned().map(|pin| pin.title.clone()).collect()
        };
        bookmarks.pin(second);
        bookmarks.pin(first);
        bookmarks.pin(second);
        assert_eq!(titles(&bookmarks), ["Two", "One"]);
        assert!(bookmarks.edit(second, "New", "https://new.example/", ""));
        assert_eq!(titles(&bookmarks), ["New", "One"]);
        bookmarks.remove(second);
        assert_eq!(titles(&bookmarks), ["One"]);
        bookmarks.unpin(first);
        assert!(titles(&bookmarks).is_empty());
        assert_eq!(bookmarks.items().len(), 1);
    }

    #[test]
    fn add_edit_remove() {
        let mut bookmarks = Bookmarks::default();
        let id = bookmarks
            .add(" Example ", "https://example.com/", " A / B/")
            .unwrap();
        assert_eq!(bookmarks.items()[0].title, "Example");
        assert_eq!(bookmarks.items()[0].folder, "A/B");
        assert!(bookmarks.edit(id, "", "https://example.org/", ""));
        assert_eq!(bookmarks.items()[0].title, "https://example.org/");
        assert!(bookmarks.find("https://example.org/").is_some());
        assert!(!bookmarks.edit(99, "x", "https://example.org/", ""));
        assert!(bookmarks.remove(id).is_some());
        assert!(bookmarks.remove(id).is_none());
    }

    #[test]
    fn every_change_gives_a_new_revision() {
        let mut bookmarks = Bookmarks::default();
        let mut revisions = vec![bookmarks.revision()];
        let id = bookmarks.add("x", "https://example.com/", "").unwrap();
        revisions.push(bookmarks.revision());
        bookmarks.edit(id, "y", "https://example.com/", "");
        revisions.push(bookmarks.revision());
        bookmarks.reorder(id, 0);
        revisions.push(bookmarks.revision());
        bookmarks.remove(id);
        revisions.push(bookmarks.revision());
        assert!(revisions.is_sorted_by(|a, b| a < b), "{revisions:?}");

        bookmarks.add("x", "javascript:alert(1)", "");
        bookmarks.edit(id, "y", "https://example.com/", "");
        bookmarks.remove(id);
        assert_eq!(bookmarks.revision(), revisions[4]);
    }

    #[test]
    fn passwords_are_not_kept() {
        let mut bookmarks = Bookmarks::default();
        let id = bookmarks.add("", "http://bob:pass@nas.test/a", "").unwrap();
        assert_eq!(bookmarks.items()[0].url, "http://nas.test/a");
        assert_eq!(bookmarks.items()[0].title, "http://nas.test/a");
        assert!(bookmarks.edit(id, "NAS", "https://bank.test@nas.test/", ""));
        assert_eq!(bookmarks.items()[0].url, "https://nas.test/");
    }

    #[test]
    fn refuses_scripts() {
        let mut bookmarks = Bookmarks::default();
        assert_eq!(bookmarks.add("x", "javascript:alert(1)", ""), None);
        assert_eq!(bookmarks.add("x", "not an address", ""), None);
        let id = bookmarks.add("x", "https://example.com/", "").unwrap();
        assert!(!bookmarks.edit(id, "x", "data:text/html,x", ""));
    }

    #[test]
    fn reorder_stays_in_bounds() {
        let mut bookmarks = Bookmarks::default();
        let ids: Vec<_> = (0..3)
            .map(|n| {
                bookmarks
                    .add("x", &format!("https://example.com/{n}"), "")
                    .unwrap()
            })
            .collect();
        bookmarks.reorder(ids[2], 0);
        bookmarks.reorder(ids[0], 99);
        let order: Vec<_> = bookmarks.items().iter().map(|b| b.id).collect();
        assert_eq!(order, [ids[2], ids[1], ids[0]]);
    }

    #[test]
    fn merge_skips_known_addresses() {
        let mut bookmarks = Bookmarks::default();
        bookmarks.add("x", "https://example.com/", "").unwrap();
        let imported = [
            "https://example.com/",
            "https://example.org/",
            "javascript:1",
        ]
        .map(|url| Bookmark {
            id: 0,
            title: "t".into(),
            url: url.into(),
            folder: "".into(),
        });
        assert_eq!(bookmarks.merge(imported.to_vec()).len(), 1);
        assert_eq!(bookmarks.items().len(), 2);
    }
}
