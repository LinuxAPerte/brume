//! What the user picks among a few names, in the settings.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TabLayout {
    #[default]
    Vertical,
    Horizontal,
}

/// Where a search goes.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SearchEngine {
    #[default]
    DuckDuckGo,
    Brave,
    Qwant,
    Startpage,
    Ecosia,
    Mojeek,
    Google,
    Bing,
    /// The address that the user gave.
    Own,
}

/// Where the bar of the bookmarks is shown.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BookmarksBar {
    Always,
    NewTab,
    #[default]
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    System,
    English,
    French,
}

/// How the interface looks. The sites never learn it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Style {
    Simple,
    /// Drawn in cells, as in the first versions.
    Cells,
}

/// A button of the simple style that the user can hide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BarButton {
    /// The view of every tab.
    Overview,
    Downloads,
    Bookmarks,
    /// Opens again what was just closed.
    Reopen,
    Mullvad,
}

/// Size of the cells that the style in cells is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CellSize {
    Fine,
    #[default]
    Normal,
    Large,
}

/// Letters of the style in cells.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Letters {
    #[default]
    Readable,
    Cells,
}

/// How the style in cells shows the icons of the sites.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SiteIcons {
    #[default]
    Cells,
    Original,
}

/// Time after which a tab that nobody looks at is closed.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CloseForgotten {
    #[default]
    Never,
    Day,
    Week,
    Month,
}

/// How soon the tabs that are not shown give their memory back.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MemorySaver {
    Economical,
    #[default]
    Balanced,
    Off,
}

/// The letters of the easy reading.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReaderSize {
    Small,
    #[default]
    Normal,
    Large,
}

/// The paper of the easy reading. `Auto` is the light or the dark one, like the interface.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReaderTone {
    #[default]
    Auto,
    Light,
    Sepia,
    Dark,
}

/// Its files are in the folder of its version. What it is allowed to do is read there, not here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Extension {
    pub id: String,
    pub version: String,
    pub is_on: bool,
    /// Has its own button in the bar.
    #[serde(default)]
    pub is_pinned: bool,
    /// A newer version that asks for more rights: the user has not accepted them.
    #[serde(default)]
    pub waiting: Option<String>,
    /// The version that this one replaced, until it started once.
    #[serde(default)]
    pub former: Option<String>,
}
