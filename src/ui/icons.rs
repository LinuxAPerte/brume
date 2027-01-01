//! The icons of the open pages, of the closed ones and of the bookmarks.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
};

use super::cells;

const BACKDROP: &str = "new-tab";

/// Start of the name of the icon of a closed tab, which is asked for like the one of a bookmark but is only in memory.
pub(super) const CLOSED: &str = "closed";

/// Icons of the open pages and pictures of the closed ones, in memory, and icons of the bookmarks, on disk.
pub struct Icons {
    pages: RefCell<HashMap<u32, Vec<u8>>>,
    pub(super) pictures: RefCell<HashMap<u32, Vec<u8>>>,
    /// The pictures of the articles that are shown, by the number of the article and their place in it.
    articles: RefCell<HashMap<(u32, usize), Vec<u8>>>,
    /// The picture of the page that the user is cutting.
    capture: RefCell<Option<Vec<u8>>>,
    /// Those of the extensions, by identifier and version.
    extensions: RefCell<HashMap<String, Vec<u8>>>,
    /// The icons that the style in cells has already shown, by the end of their address.
    pub(super) cells: cells::Drawn,
    version: Cell<u32>,
    /// Goes up with each stored icon.
    revision: Cell<u64>,
    pub(super) folder: PathBuf,
    /// Names of the files in the folder. Asking Windows for each bookmark would take too long. The number goes up each
    /// time that an icon changes.
    kept: RefCell<HashMap<String, u32>>,
    /// Changes with the image of the new tab. `None` without one.
    backdrop: Cell<Option<u32>>,
}

impl Icons {
    pub fn new(folder: PathBuf) -> Self {
        let files = fs::read_dir(&folder).into_iter().flatten().flatten();
        let kept = files.filter_map(|file| file.file_name().into_string().ok());
        Self {
            kept: RefCell::new(kept.map(|name| (name, 0)).collect()),
            pages: RefCell::default(),
            pictures: RefCell::default(),
            articles: RefCell::default(),
            capture: RefCell::default(),
            extensions: RefCell::default(),
            cells: cells::Drawn::default(),
            version: Cell::default(),
            revision: Cell::default(),
            backdrop: Cell::new(folder.with_file_name(BACKDROP).exists().then_some(0)),
            folder,
        }
    }

    /// Where the image of the new tab is kept.
    pub fn backdrop(&self) -> PathBuf {
        self.folder.with_file_name(BACKDROP)
    }

    pub fn backdrop_changed(&self) {
        self.version.set(self.version.get() + 1);
        let is_there = self.backdrop().exists();
        self.backdrop.set(is_there.then_some(self.version.get()));
    }

    pub fn backdrop_version(&self) -> Option<u32> {
        self.backdrop.get()
    }

    /// Replaces the icon of a tab and returns its version, which is never used twice: the interface
    /// would show the old image again.
    pub fn set(&self, tab: u32, icon: Vec<u8>) -> Option<u32> {
        self.cells.forget(&format!("tabs/{tab}"));
        let mut pages = self.pages.borrow_mut();
        if icon.is_empty() {
            pages.remove(&tab);
            return None;
        }
        self.version.set(self.version.get() + 1);
        pages.insert(tab, icon);
        Some(self.version.get())
    }

    /// Forgets the icons of the other tabs.
    pub fn retain(&self, is_wanted: impl Fn(u32) -> bool) {
        self.pages.borrow_mut().retain(|tab, _| {
            let stays = is_wanted(*tab);
            if !stays {
                self.cells.forget(&format!("tabs/{tab}"));
            }
            stays
        });
    }

    /// Name of the icon of a closed tab: its own, or the one of the bookmark of `url`.
    pub fn closed_name(&self, tab: u32, url: &str) -> Option<String> {
        let is_known = self.pages.borrow().contains_key(&tab);
        let own = is_known.then(|| format!("{CLOSED}{tab}"));
        own.or_else(|| self.kept_name(url))
    }

    /// The icon of a tab, as a PNG file.
    pub fn of_tab(&self, tab: u32) -> Option<Vec<u8>> {
        self.pages.borrow().get(&tab).cloned()
    }

    /// Keeps the picture of the page of a tab, and returns its version.
    pub fn set_picture(&self, tab: u32, picture: Vec<u8>) -> u32 {
        self.pictures.borrow_mut().insert(tab, picture);
        self.next_number()
    }

    /// Never given twice.
    pub fn next_number(&self) -> u32 {
        self.version.set(self.version.get() + 1);
        self.version.get()
    }

    pub fn set_capture(&self, picture: Option<Vec<u8>>) {
        self.capture.replace(picture);
    }

    pub fn capture(&self) -> Option<Vec<u8>> {
        self.capture.borrow().clone()
    }

    pub fn set_article_picture(&self, article: u32, place: usize, picture: Vec<u8>) {
        self.articles.borrow_mut().insert((article, place), picture);
    }

    pub(super) fn article_picture(&self, path: &str) -> Option<Vec<u8>> {
        let (article, place) = path.split_once('/')?;
        let name = (article.parse().ok()?, place.parse().ok()?);
        self.articles.borrow().get(&name).cloned()
    }

    pub fn keep_extension(&self, name: String, icon: Vec<u8>) {
        self.extensions.borrow_mut().insert(name, icon);
    }

    pub(super) fn extension(&self, name: &str) -> Option<Vec<u8>> {
        self.extensions.borrow().get(name).cloned()
    }

    pub fn keep_articles(&self, shown: &HashSet<u32>) {
        let mut articles = self.articles.borrow_mut();
        articles.retain(|(article, _), _| shown.contains(article));
    }

    /// The picture of the page of a tab, as a JPEG file.
    pub fn picture(&self, tab: u32) -> Option<Vec<u8>> {
        self.pictures.borrow().get(&tab).cloned()
    }

    pub fn forget_picture(&self, tab: u32) {
        self.pictures.borrow_mut().remove(&tab);
    }

    /// Gives a tab that is not loaded the icon of another one, or of the bookmark of `url`.
    pub fn guess(&self, tab: u32, twin: Option<u32>, url: &str) -> Option<u32> {
        let shown = twin.and_then(|twin| self.pages.borrow().get(&twin).cloned());
        self.set(tab, shown.or_else(|| self.kept(&file_name(url)))?)
    }

    /// Stores the icon of a tab for the bookmark of `url`. A letter replaces a missing icon, so
    /// failing to write it is not an error.
    pub fn keep(&self, tab: u32, url: &str) {
        if let Some(icon) = self.pages.borrow().get(&tab) {
            let name = file_name(url);
            if self.kept(&name).as_ref() == Some(icon) {
                return;
            }
            let written = fs::create_dir_all(&self.folder)
                .and_then(|()| fs::write(self.folder.join(&name), icon));
            if written.is_ok() {
                self.cells.forget(&format!("bookmarks/{name}"));
                self.revision.set(self.revision.get() + 1);
                let mut kept = self.kept.borrow_mut();
                kept.entry(name)
                    .and_modify(|number| *number += 1)
                    .or_insert(0);
            }
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision.get()
    }

    pub fn forget(&self, url: &str) {
        let name = file_name(url);
        let _ = fs::remove_file(self.folder.join(&name));
        self.cells.forget(&format!("bookmarks/{name}"));
        self.kept.borrow_mut().remove(&name);
    }

    /// The stored icon of this name, as a PNG file.
    pub fn kept(&self, name: &str) -> Option<Vec<u8>> {
        let name = file_of(name);
        let is_known = self.kept.borrow().contains_key(name);
        is_known.then(|| fs::read(self.folder.join(name)).ok())?
    }

    /// Name of the stored icon, if there is one. It changes with the icon: the interface would show the old image again.
    pub fn kept_name(&self, url: &str) -> Option<String> {
        let name = file_name(url);
        match *self.kept.borrow().get(&name)? {
            0 => Some(name),
            number => Some(format!("{number}/{name}")),
        }
    }
}

/// The file of a stored icon, without the number of its name.
pub(super) fn file_of(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// Addresses hold characters that Windows refuses in file names. The name must not change between
/// versions, which rules out the hasher of the standard library (this is FNV-1a).
fn file_name(url: &str) -> String {
    let hash = url.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}.png")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{content, image_type};

    #[test]
    fn icons_change_version() {
        let icons = Icons::new(std::env::temp_dir().join("brume-no-icons"));
        assert_eq!(icons.set(1, vec![1]), Some(1));
        assert_eq!(icons.set(1, vec![2]), Some(2));
        assert_eq!(content("/icons/tabs/1/2", &icons).unwrap().body, [2]);
        assert_eq!(icons.set(1, Vec::new()), None);
        assert_eq!(icons.set(1, vec![3]), Some(3));
        icons.set(1, Vec::new());
        assert!(content("/icons/tabs/1/2", &icons).is_none());
    }

    #[test]
    fn the_icon_of_a_closed_tab_stays_until_it_is_forgotten() {
        let logo = include_bytes!("../../assets/icons/32.png").to_vec();
        let icons = Icons::new(std::env::temp_dir().join("brume-no-icons"));
        icons.set(1, logo.clone());
        icons.set(12, logo.clone());
        let name = icons.closed_name(12, "https://example.com/").unwrap();
        let address = format!("/icons/bookmarks/{name}");
        assert_eq!(content(&address, &icons).unwrap().body, logo);
        assert!(content(&format!("{address}?cells=12"), &icons).is_some());
        assert!(content("/icons/bookmarks/closed", &icons).is_none());
        icons.retain(|tab| tab == 1);
        assert!(content(&address, &icons).is_none());
        assert!(content(&format!("{address}?cells=12"), &icons).is_none());
        assert_eq!(icons.closed_name(12, "https://example.com/"), None);
        assert!(content("/icons/tabs/1/1", &icons).is_some());
    }

    #[test]
    fn an_icon_can_be_asked_for_in_cells() {
        let folder = std::env::temp_dir().join(format!("brume-cells-{}", std::process::id()));
        let logo = include_bytes!("../../assets/icons/64.png").to_vec();
        let url = "https://example.com/";
        let icons = Icons::new(folder.clone());
        icons.set(1, logo.clone());
        icons.keep(1, url);
        let kept = format!("/icons/bookmarks/{}", icons.kept_name(url).unwrap());
        let body = |address: &str| Some(content(address, &icons)?.body);
        for address in ["/icons/tabs/1/1", &kept] {
            assert_eq!(body(address).unwrap(), logo);
            assert_eq!(body(&format!("{address}?")).unwrap(), logo);
            for side in [12, 16] {
                let drawn = body(&format!("{address}?cells={side}")).unwrap();
                assert_eq!(image_type(&drawn), Some("image/png"));
                assert_eq!(drawn[16..24], [0, 0, 0, side, 0, 0, 0, side]);
            }
            for other in ["", "0", "13", "64", "-12", "x", "99999999999999999999"] {
                assert_eq!(body(&format!("{address}?cells={other}")), None, "{other}");
            }
        }
        assert!(body("/index.html?demo").is_some());

        // The drawing goes with the icon, and follows it.
        icons.set(1, vec![1]);
        assert_eq!(body("/icons/tabs/1/2?cells=12"), None);
        icons.keep(1, url);
        assert_eq!(body(&format!("{kept}?cells=12")), None);
        icons.set(1, logo);
        assert!(body("/icons/tabs/1/3?cells=12").is_some());
        icons.keep(1, url);
        assert!(body(&format!("{kept}?cells=12")).is_some());
        icons.set(1, Vec::new());
        icons.forget(url);
        for address in ["/icons/tabs/1/3", &kept] {
            assert_eq!(body(&format!("{address}?cells=12")), None);
        }
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_disk_is_only_searched_at_the_start() {
        let name = format!("brume-icons-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let url = "https://example.com/";
        let icons = Icons::new(folder.clone());
        icons.set(1, vec![1]);
        icons.keep(1, url);
        let name = icons.kept_name(url).unwrap();
        assert_eq!(fs::read(folder.join(&name)).unwrap(), [1]);

        let icons = Icons::new(folder.clone());
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(icons.kept_name(url), Some(name));
        icons.forget(url);
        assert_eq!(icons.kept_name(url), None);
    }
}
