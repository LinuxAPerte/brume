//! Files of the interface, embedded in the program.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
};

use crate::{
    engine::content::{Content, ORIGIN},
    timeline,
};

/// Start page of the interface. `ui/demo.js` reads the end of the address.
pub fn address(is_demo: bool) -> String {
    format!("{ORIGIN}/index.html{}", if is_demo { "?demo" } else { "" })
}

/// The page, with its scripts and its style sheets: see `build/interface.rs`.
const PAGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/interface.html"));

/// Lists the other files with their type. The path is the one used by the page.
macro_rules! files {
    ($($path:literal => $mime:literal),+ $(,)?) => {
        &[$(($path, $mime, include_bytes!(concat!("../../ui", $path)) as &[u8])),+]
    };
}

const FILES: &[(&str, &str, &[u8])] = files! {
    "/art/coast-day.png" => "image/png",
    "/art/coast-night.png" => "image/png",
    "/art/logo.png" => "image/png",
    "/art/look/cells-dark.webp" => "image/webp",
    "/art/look/cells-light.webp" => "image/webp",
    "/art/look/narrow-dark.webp" => "image/webp",
    "/art/look/narrow-light.webp" => "image/webp",
    "/art/look/simple-dark.webp" => "image/webp",
    "/art/look/simple-light.webp" => "image/webp",
    "/art/look/top-dark.webp" => "image/webp",
    "/art/look/top-light.webp" => "image/webp",
    "/art/trait-asleep-still.png" => "image/png",
    "/art/trait-asleep.png" => "image/png",
    "/art/trait-cle-still.png" => "image/png",
    "/art/trait-cle.png" => "image/png",
    "/art/trait-danger-still.png" => "image/png",
    "/art/trait-danger.png" => "image/png",
    "/art/trait-downloading-still.png" => "image/png",
    "/art/trait-downloading.png" => "image/png",
    "/art/trait-error-still.png" => "image/png",
    "/art/trait-error.png" => "image/png",
    "/art/trait-idle-still.png" => "image/png",
    "/art/trait-idle.png" => "image/png",
    "/art/trait-loading-still.png" => "image/png",
    "/art/trait-loading.png" => "image/png",
    "/art/trait-nothing-still.png" => "image/png",
    "/art/trait-nothing.png" => "image/png",
    "/art/trait-plateau-still.png" => "image/png",
    "/art/trait-plateau.png" => "image/png",
    "/art/trait-searching-still.png" => "image/png",
    "/art/trait-searching.png" => "image/png",
    "/art/trait-signet-still.png" => "image/png",
    "/art/trait-signet.png" => "image/png",
    "/art/trait-waiting-still.png" => "image/png",
    "/art/trait-waiting.png" => "image/png",
    "/fonts/atkinson-hyperlegible-mono.woff2" => "font/woff2",
    "/fonts/departure-mono.woff2" => "font/woff2",
};

const BACKDROP: &str = "new-tab";

/// Icons of the open pages and pictures of the closed ones, in memory, and icons of the bookmarks, on disk.
pub struct Icons {
    pages: RefCell<HashMap<u32, Vec<u8>>>,
    pictures: RefCell<HashMap<u32, Vec<u8>>>,
    version: Cell<u32>,
    folder: PathBuf,
    /// Names of the files in the folder. Asking Windows for each bookmark would take too long.
    kept: RefCell<HashSet<String>>,
    /// Changes with the image of the new tab. `None` without one.
    backdrop: Cell<Option<u32>>,
}

/// The type of a file that can be shown behind the new tab.
pub fn image_type(image: &[u8]) -> Option<&'static str> {
    match image {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        _ => None,
    }
}

impl Icons {
    pub fn new(folder: PathBuf) -> Self {
        let files = fs::read_dir(&folder).into_iter().flatten().flatten();
        let kept = files.filter_map(|file| file.file_name().into_string().ok());
        Self {
            kept: RefCell::new(kept.collect()),
            pages: RefCell::default(),
            pictures: RefCell::default(),
            version: Cell::default(),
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
        let mut pages = self.pages.borrow_mut();
        if icon.is_empty() {
            pages.remove(&tab);
            return None;
        }
        self.version.set(self.version.get() + 1);
        pages.insert(tab, icon);
        Some(self.version.get())
    }

    /// The icon of a tab, as a PNG file.
    pub fn of_tab(&self, tab: u32) -> Option<Vec<u8>> {
        self.pages.borrow().get(&tab).cloned()
    }

    /// Keeps the picture of the page of a tab, and returns its version.
    pub fn set_picture(&self, tab: u32, picture: Vec<u8>) -> u32 {
        self.version.set(self.version.get() + 1);
        self.pictures.borrow_mut().insert(tab, picture);
        self.version.get()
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
        let kept = || fs::read(self.folder.join(self.kept_name(url)?)).ok();
        self.set(tab, shown.or_else(kept)?)
    }

    /// Stores the icon of a tab for the bookmark of `url`. A letter replaces a missing icon, so
    /// failing to write it is not an error.
    pub fn keep(&self, tab: u32, url: &str) {
        if let Some(icon) = self.pages.borrow().get(&tab) {
            let name = file_name(url);
            let written = fs::create_dir_all(&self.folder)
                .and_then(|()| fs::write(self.folder.join(&name), icon));
            if written.is_ok() {
                self.kept.borrow_mut().insert(name);
            }
        }
    }

    pub fn forget(&self, url: &str) {
        let name = file_name(url);
        let _ = fs::remove_file(self.folder.join(&name));
        self.kept.borrow_mut().remove(&name);
    }

    /// The stored icon of this name, as a PNG file.
    pub fn kept(&self, name: &str) -> Option<Vec<u8>> {
        let is_known = self.kept.borrow().contains(name);
        is_known.then(|| fs::read(self.folder.join(name)).ok())?
    }

    /// Name of the stored icon, if there is one.
    pub fn kept_name(&self, url: &str) -> Option<String> {
        let name = file_name(url);
        self.kept.borrow().contains(&name).then_some(name)
    }
}

/// Finds a file of the interface or an icon.
pub fn content(path: &str, icons: &Icons) -> Option<Content> {
    timeline::mark_name("the interface asks for", path);
    let icon = |body| {
        Some(Content {
            mime: "image/png",
            body,
        })
    };
    if let Some(rest) = path.strip_prefix("/icons/tabs/") {
        let tab = rest.split('/').next()?.parse().ok()?;
        return icon(icons.pages.borrow().get(&tab)?.clone());
    }
    if let Some(rest) = path.strip_prefix("/pictures/") {
        let tab = rest.split('/').next()?.parse().ok()?;
        return Some(Content {
            mime: "image/jpeg",
            body: icons.pictures.borrow().get(&tab)?.clone(),
        });
    }
    if path.starts_with("/new-tab/") {
        let body = fs::read(icons.backdrop()).ok()?;
        return Some(Content {
            mime: image_type(&body)?,
            body,
        });
    }
    if let Some(name) = path.strip_prefix("/icons/bookmarks/") {
        let is_plain = name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.');
        return if is_plain {
            icon(fs::read(icons.folder.join(name)).ok()?)
        } else {
            None
        };
    }
    if path == "/index.html" {
        return Some(Content {
            mime: "text/html; charset=utf-8",
            body: PAGE.to_vec(),
        });
    }
    let (_, mime, body) = FILES.iter().find(|(known, ..)| *known == path)?;
    Some(Content {
        mime,
        body: body.to_vec(),
    })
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
#[path = "../../build/interface.rs"]
mod assembly;
#[cfg(test)]
mod page;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_embedded_files_only() {
        let icons = Icons::new(std::env::temp_dir().join("brume-no-icons"));
        assert_eq!(
            content("/index.html", &icons).unwrap().mime,
            "text/html; charset=utf-8"
        );
        for path in [
            "/",
            "/../Cargo.toml",
            "/icons/bookmarks/../x",
            "/icons/tabs/x/1",
            "/nothing",
            // They are in the page.
            "/main.js",
            "/css/theme.css",
        ] {
            assert!(content(path, &icons).is_none(), "{path}");
        }
    }

    #[test]
    fn every_file_is_embedded() {
        fn visit(folder: &std::path::Path, root: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    visit(&path, root, found);
                } else {
                    let name = path.strip_prefix(root).unwrap().to_string_lossy();
                    found.push(format!("/{}", name.replace('\\', "/")));
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let mut found = Vec::new();
        visit(&root, &root, &mut found);
        let interface = assembly::assemble(&root).unwrap();
        for name in found {
            let is_in_the_page = interface.files.iter().any(|path| name[1..] == *path);
            let is_served = FILES.iter().any(|(path, ..)| *path == name);
            assert!(
                name == "/index.html" || is_in_the_page != is_served,
                "{name}"
            );
        }
    }

    #[test]
    fn languages_have_the_same_texts() {
        let keys = |path: &str| -> Vec<String> {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
            let text = fs::read_to_string(root.join("ui/texts").join(path)).unwrap();
            text.lines()
                .filter_map(|line| line.trim().strip_prefix('"')?.split_once("\":"))
                .map(|(key, _)| key.to_owned())
                .collect()
        };
        let main = keys("en.js");
        assert!(main.len() > 100);
        assert_eq!(main, keys("fr.js"));
        let data = keys("en-data.js");
        assert_eq!(data, keys("fr-data.js"));
        // The second file would hide a text of the first one.
        assert!(!data.is_empty() && data.iter().all(|key| !main.contains(key)));
    }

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
