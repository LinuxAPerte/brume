//! Browsers of the user, found by their folders.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;

use crate::platform::shell;

/// Folders of Windows where the browsers keep the data of the user.
#[cfg(windows)]
#[derive(Debug, Clone)]
pub struct Roots {
    pub local: PathBuf,
    pub roaming: PathBuf,
}

/// The folder of the user, where every browser of Linux has its own.
#[cfg(target_os = "linux")]
#[derive(Debug, Clone)]
pub struct Roots {
    pub home: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Browser {
    Chrome,
    Edge,
    Brave,
    Firefox,
}

#[cfg(windows)]
impl Roots {
    /// `folder` stands for the ones of the user, for the tests.
    pub fn new(folder: Option<&Path>) -> Option<Self> {
        Some(match folder {
            Some(folder) => Self {
                local: folder.join("Local"),
                roaming: folder.join("Roaming"),
            },
            None => Self {
                local: shell::local_data_folder()?,
                roaming: shell::roaming_data_folder()?,
            },
        })
    }

    pub(super) fn chromium(&self) -> Vec<(Browser, PathBuf)> {
        CHROMIUM
            .iter()
            .map(|(browser, folder)| (*browser, self.local.join(folder)))
            .collect()
    }

    pub(super) fn firefox(&self) -> Vec<PathBuf> {
        vec![self.roaming.join(r"Mozilla\Firefox")]
    }
}

#[cfg(target_os = "linux")]
impl Roots {
    /// `folder` stands for the one of the user, for the tests.
    pub fn new(folder: Option<&Path>) -> Option<Self> {
        let home = folder.map_or_else(shell::home_folder, Path::to_owned);
        Some(Self { home })
    }

    pub(super) fn chromium(&self) -> Vec<(Browser, PathBuf)> {
        CHROMIUM
            .iter()
            .map(|(browser, folder)| (*browser, self.home.join(folder)))
            .collect()
    }

    pub(super) fn firefox(&self) -> Vec<PathBuf> {
        FIREFOX
            .iter()
            .map(|folder| self.home.join(folder))
            .collect()
    }
}

/// A profile of a browser.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Source {
    pub browser: Browser,
    /// Name given by the user, or the one of the folder.
    pub profile: String,
    #[serde(skip)]
    pub folder: PathBuf,
}

/// Chromium browsers, with their folder in the local data.
#[cfg(windows)]
const CHROMIUM: [(Browser, &str); 3] = [
    (Browser::Chrome, r"Google\Chrome\User Data"),
    (Browser::Edge, r"Microsoft\Edge\User Data"),
    (Browser::Brave, r"BraveSoftware\Brave-Browser\User Data"),
];

/// The same, from the packages of the system and from Flatpak.
#[cfg(target_os = "linux")]
const CHROMIUM: [(Browser, &str); 6] = [
    (Browser::Chrome, ".config/google-chrome"),
    (Browser::Edge, ".config/microsoft-edge"),
    (Browser::Brave, ".config/BraveSoftware/Brave-Browser"),
    (
        Browser::Chrome,
        ".var/app/com.google.Chrome/config/google-chrome",
    ),
    (
        Browser::Edge,
        ".var/app/com.microsoft.Edge/config/microsoft-edge",
    ),
    (
        Browser::Brave,
        ".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser",
    ),
];

/// Firefox, from the packages of the system, its new place, Snap and Flatpak.
#[cfg(target_os = "linux")]
const FIREFOX: [&str; 4] = [
    ".mozilla/firefox",
    ".config/mozilla/firefox",
    "snap/firefox/common/.mozilla/firefox",
    ".var/app/org.mozilla.firefox/.mozilla/firefox",
];

/// Every profile that has something to import.
pub fn find(roots: &Roots) -> Vec<Source> {
    let mut sources = Vec::new();
    for (browser, folder) in roots.chromium() {
        chromium_profiles(browser, &folder, &mut sources);
    }
    for folder in roots.firefox() {
        firefox_profiles(&folder, &mut sources);
    }
    sources
}

fn chromium_profiles(browser: Browser, folder: &Path, sources: &mut Vec<Source>) {
    let names = profile_names(folder);
    let mut found: Vec<_> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let is_profile = name == "Default" || name.starts_with("Profile ");
            let has_data = ["Bookmarks", "History"]
                .iter()
                .any(|file| entry.path().join(file).is_file());
            (is_profile && has_data).then(|| Source {
                browser,
                profile: names
                    .as_ref()
                    .and_then(|names| names[&name]["name"].as_str())
                    .unwrap_or(&name)
                    .to_owned(),
                folder: entry.path(),
            })
        })
        .collect();
    found.sort_by(|a, b| a.folder.cmp(&b.folder));
    sources.append(&mut found);
}

/// The file also holds a key that protects the cookies: only the names are taken from it.
fn profile_names(folder: &Path) -> Option<Value> {
    let text = fs::read(folder.join("Local State")).ok()?;
    let mut state: Value = serde_json::from_slice(&text).ok()?;
    Some(state["profile"]["info_cache"].take())
}

fn firefox_profiles(folder: &Path, sources: &mut Vec<Source>) {
    let Ok(text) = fs::read(folder.join("profiles.ini")) else {
        return;
    };
    let text = String::from_utf8_lossy(&text);
    for section in text.split("\n[").filter(|section| {
        let title = section.trim_start_matches(['\u{feff}', '[']);
        title.starts_with("Profile")
    }) {
        let value = |name: &str| {
            section.lines().find_map(|line| {
                let (key, value) = line.split_once('=')?;
                (key.trim() == name).then(|| value.trim())
            })
        };
        let Some(path) = value("Path") else { continue };
        let folder = if value("IsRelative") == Some("0") {
            PathBuf::from(path)
        } else {
            // The file always has the separators of Linux.
            folder.join(path.split('/').collect::<PathBuf>())
        };
        if folder.join("places.sqlite").is_file() {
            sources.push(Source {
                browser: Browser::Firefox,
                profile: value("Name").unwrap_or("default").to_owned(),
                folder,
            });
        }
    }
}
