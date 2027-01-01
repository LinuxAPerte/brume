//! Choices of the user.

use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

pub use super::choices::{
    BarButton, BookmarksBar, CellSize, CloseForgotten, Extension, Language, Letters, MemorySaver,
    ReaderSize, ReaderTone, SearchEngine, SiteIcons, Style, TabLayout, Theme,
};
use super::{
    files::{self, ReadError},
    searching,
};
use crate::{
    engine::requests::Permission, platform::window::Placement, privacy::site_data::EVERY_SITE,
};

/// Heights of a tab in the column, in logical pixels.
const TAB_HEIGHTS: std::ops::RangeInclusive<u8> = 28..=44;

/// The blue of Brume.
pub const ACCENT: &str = "#1f3df0";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub style: Style,
    /// The styles that the user asked for: only those are offered in the menu.
    pub styles: BTreeSet<Style>,
    /// Colour chosen by the user, as `#rrggbb`.
    pub accent: String,
    pub tab_height: u8,
    /// Of the simple style, from clear (0) to tinted (100).
    pub glass: u8,
    pub reader_size: ReaderSize,
    pub reader_tone: ReaderTone,
    pub bar_buttons: BTreeSet<BarButton>,
    pub cell_size: CellSize,
    pub letters: Letters,
    pub site_icons: SiteIcons,
    /// The addresses of the tabs are written on the disk while the browser is open, for the start after a sudden stop.
    pub offer_reopen: bool,
    /// Open the tabs of the last time at each start. Their addresses then stay on the disk.
    pub reopen_tabs: bool,
    /// The groups of tabs are written on the disk when the browser closes.
    pub keep_groups: bool,
    /// Proposes groups when many tabs are in none.
    pub offer_groups: bool,
    /// Tells when a page is already open in another tab.
    pub offer_open_tab: bool,
    /// Shows the page of the tab under the mouse.
    pub hover_preview: bool,
    /// At the next start, Brume draws its bars itself. The style in cells does not have them.
    pub fast_bars: bool,
    pub tab_layout: TabLayout,
    pub sidebar_collapsed: bool,
    pub bookmarks_bar: BookmarksBar,
    pub bookmark_names: bool,
    /// Brume proposed this bar after an import.
    pub bar_offered: bool,
    pub theme: Theme,
    pub language: Language,
    pub search_engine: SearchEngine,
    /// The address of the user for a search, with `%s` in the place of the words.
    pub search_address: String,
    pub blocker: bool,
    /// The blocker also hides the banners about cookies. Not for somebody who had Brume before this choice.
    #[serde(default)]
    pub hide_banners: bool,
    /// Tells the sites not to sell nor share what they learn, with the signal "Global Privacy Control". Not for somebody who
    /// had Brume before this choice.
    #[serde(default)]
    pub refuse_tracking: bool,
    /// What is typed stays in the page until the user sends it.
    pub hold_typed: bool,
    /// A file that can act is set aside until the user answers.
    pub isolate_files: bool,
    /// The sign-ins and the data of the sites go away with the window. The cache and the history always do.
    pub forget_sites: bool,
    /// Sites where the blocker is off.
    pub unblocked_sites: BTreeSet<String>,
    pub https_only: bool,
    /// Sites that may be opened without encryption.
    pub http_sites: BTreeSet<String>,
    pub clean_links: bool,
    /// Sites whose data is kept when the browser closes.
    pub kept_sites: BTreeSet<String>,
    pub memory_saver: MemorySaver,
    pub close_forgotten: CloseForgotten,
    /// Sites whose tabs never sleep.
    pub awake_sites: BTreeSet<String>,
    /// Sites without the scripts of the other ones, and whose films wait for a press.
    pub turbo_sites: BTreeSet<String>,
    /// Sites that the other programs cannot see on the screen.
    pub veiled_sites: BTreeSet<String>,
    /// Remembered answers, by origin.
    pub permissions: BTreeMap<String, BTreeMap<Permission, bool>>,
    /// Extensions that the user added. There are none on Linux.
    pub extensions: Vec<Extension>,
    /// Asks the stores for newer versions of the extensions.
    pub extension_updates: bool,
    /// When they were last asked, in seconds since 1970.
    pub extensions_checked: u64,
    /// Folder of the downloads, or the one of Windows.
    pub download_folder: Option<PathBuf>,
    pub ask_download_folder: bool,
    /// Brume looks for its new versions by itself.
    pub update_check: bool,
    pub mullvad: bool,
    /// The first opening was seen. A file of an older version says nothing of it: its user knows Brume.
    pub welcomed: bool,
    /// Days when Brume was opened, up to the one where it proposes to open the links, and the last of them.
    pub days: u8,
    pub last_day: u64,
    /// The version that was welcomed last. Empty in the file of a version that did not say it.
    pub arrived: String,
    pub proxy_host: String,
    pub proxy_port: u16,
    pub window: Option<Placement>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            // A file that does not name a style comes from a version that only had this one.
            style: Style::Cells,
            styles: [Style::Cells].into(),
            accent: ACCENT.into(),
            tab_height: 36,
            glass: 100,
            reader_size: ReaderSize::Normal,
            reader_tone: ReaderTone::Auto,
            bar_buttons: [BarButton::Overview, BarButton::Downloads].into(),
            cell_size: CellSize::default(),
            letters: Letters::default(),
            site_icons: SiteIcons::default(),
            offer_reopen: true,
            reopen_tabs: false,
            keep_groups: false,
            offer_groups: true,
            offer_open_tab: true,
            hover_preview: true,
            fast_bars: false,
            tab_layout: TabLayout::default(),
            sidebar_collapsed: false,
            bookmarks_bar: BookmarksBar::default(),
            bookmark_names: true,
            bar_offered: false,
            theme: Theme::default(),
            language: Language::default(),
            search_engine: SearchEngine::default(),
            search_address: String::new(),
            blocker: true,
            hide_banners: true,
            refuse_tracking: true,
            hold_typed: true,
            isolate_files: true,
            forget_sites: true,
            unblocked_sites: BTreeSet::new(),
            https_only: true,
            http_sites: BTreeSet::new(),
            clean_links: true,
            kept_sites: BTreeSet::new(),
            memory_saver: MemorySaver::default(),
            close_forgotten: CloseForgotten::default(),
            awake_sites: BTreeSet::new(),
            turbo_sites: BTreeSet::new(),
            veiled_sites: BTreeSet::new(),
            permissions: BTreeMap::new(),
            extensions: Vec::new(),
            extension_updates: true,
            extensions_checked: 0,
            download_folder: None,
            ask_download_folder: false,
            update_check: true,
            mullvad: false,
            welcomed: true,
            days: 0,
            last_day: 0,
            arrived: String::new(),
            // Address of the proxy inside the Mullvad VPN.
            proxy_host: "10.64.0.1".into(),
            proxy_port: 1080,
            window: None,
        }
    }
}

impl Settings {
    /// The sites whose data outlives the window, for `site_data`.
    pub fn sites_to_keep(&self) -> Vec<String> {
        if self.forget_sites {
            self.kept_sites.iter().cloned().collect()
        } else {
            vec![EVERY_SITE.into()]
        }
    }

    /// Those that keep their own settings when Brume closes, even turned off.
    pub fn extensions_to_keep(&self) -> Vec<String> {
        self.extensions.iter().map(|one| one.id.clone()).collect()
    }

    pub fn search_address(&self) -> &str {
        match self.search_engine {
            SearchEngine::Own if searching::is_address(&self.search_address) => {
                &self.search_address
            }
            engine => searching::address(engine),
        }
    }

    /// The name of the engine, or the site of the address that the user gave.
    pub fn search_name(&self) -> String {
        let name = searching::name(self.search_engine).map(str::to_owned);
        name.or_else(|| {
            searching::search("", self.search_address())?
                .host_str()
                .map(str::to_owned)
        })
        .unwrap_or_default()
    }

    /// An error means that the choices of the user are unknown: the default ones are not a safe
    /// replacement, as they connect without the proxy.
    pub fn load(path: &Path) -> Result<Self, ReadError> {
        let is_new = !path.exists();
        let mut settings: Self = files::read(path)?;
        if is_new {
            settings.style = Style::Simple;
            settings.styles.clear();
            settings.welcomed = false;
        }
        if !is_proxy_host(&settings.proxy_host) || settings.proxy_port == 0 {
            let default = Self::default();
            settings.proxy_host = default.proxy_host;
            settings.proxy_port = default.proxy_port;
        }
        if !is_accent(&settings.accent) {
            settings.accent = ACCENT.into();
        }
        settings.set_tab_height(settings.tab_height);
        settings.set_glass(settings.glass);
        settings.styles.insert(settings.style);
        Ok(settings)
    }

    pub fn show_in(&mut self, style: Style) {
        self.style = style;
        self.styles.insert(style);
    }

    pub fn set_glass(&mut self, tint: u8) {
        self.glass = tint.min(100);
    }

    pub fn set_tab_height(&mut self, height: u8) {
        self.tab_height = height.clamp(*TAB_HEIGHTS.start(), *TAB_HEIGHTS.end());
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        files::write(path, self)
    }
}

/// The colour ends up in a style sheet.
pub fn is_accent(colour: &str) -> bool {
    colour.strip_prefix('#').is_some_and(|digits| {
        digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit())
    })
}

/// The host ends up on the command line of the engine, so only plain names and addresses pass.
pub fn is_proxy_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && !host.starts_with(['-', '.'])
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("brume-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn what_the_sites_see_only_changes_by_itself_for_a_new_user() {
        assert!(Settings::default().hide_banners && Settings::default().refuse_tracking);
        let former: Settings = serde_json::from_str("{}").unwrap();
        assert!(!former.hide_banners && !former.refuse_tracking && former.blocker);
    }

    #[test]
    fn protective_defaults() {
        let settings = Settings::default();
        assert!(settings.blocker && settings.https_only && settings.clean_links);
        assert!(!settings.mullvad && settings.kept_sites.is_empty());
        assert_eq!(
            (settings.proxy_host.as_str(), settings.proxy_port),
            ("10.64.0.1", 1080)
        );
    }

    #[test]
    fn a_former_version_keeps_its_style() {
        let folder = folder("style");
        let path = folder.join("settings.json");
        let styles = |path: &Path| {
            let settings = Settings::load(path).unwrap();
            (
                settings.style,
                settings.styles.into_iter().collect::<Vec<_>>(),
            )
        };
        assert_eq!(styles(&path), (Style::Simple, vec![Style::Simple]));
        std::fs::write(&path, r#"{"theme":"dark"}"#).unwrap();
        assert_eq!(styles(&path), (Style::Cells, vec![Style::Cells]));
        std::fs::write(
            &path,
            r#"{"style":"simple","styles":["cells"],"accent":"red;"}"#,
        )
        .unwrap();
        assert_eq!(
            styles(&path),
            (Style::Simple, vec![Style::Simple, Style::Cells])
        );
        assert_eq!(Settings::load(&path).unwrap().accent, ACCENT);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn survives_a_restart() {
        let folder = folder("settings");
        let path = folder.join("settings.json");
        let mut settings = Settings {
            theme: Theme::Dark,
            ..Default::default()
        };
        settings.kept_sites.insert("example.com".into());
        settings.permissions.insert(
            "https://example.com".into(),
            [(Permission::Camera, false)].into(),
        );
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), settings);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_former_version_gets_the_usual_cells_and_keeps_its_tabs() {
        let folder = folder("cells");
        let path = folder.join("settings.json");
        std::fs::write(&path, r#"{"tabHeight":40,"memorySaver":"off"}"#).unwrap();
        let former = Settings::load(&path).unwrap();
        assert_eq!(
            former,
            Settings {
                tab_height: 40,
                memory_saver: MemorySaver::Off,
                cell_size: CellSize::Normal,
                letters: Letters::Readable,
                site_icons: SiteIcons::Cells,
                close_forgotten: CloseForgotten::Never,
                hide_banners: false,
                refuse_tracking: false,
                ..Default::default()
            }
        );
        let chosen = Settings {
            cell_size: CellSize::Fine,
            letters: Letters::Cells,
            site_icons: SiteIcons::Original,
            close_forgotten: CloseForgotten::Week,
            ..former
        };
        chosen.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), chosen);
        let written = std::fs::read_to_string(&path).unwrap();
        let written: serde_json::Value = serde_json::from_str(&written).unwrap();
        for (name, value) in [
            ("cellSize", "fine"),
            ("letters", "cells"),
            ("siteIcons", "original"),
            ("closeForgotten", "week"),
        ] {
            assert_eq!(written[name], value);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn accepts_only_what_it_understands() {
        let folder = folder("damaged");
        let path = folder.join("settings.json");
        std::fs::write(&path, r#"{"theme":"light","unknown":1}"#).unwrap();
        assert_eq!(
            Settings::load(&path).unwrap(),
            Settings {
                theme: Theme::Light,
                hide_banners: false,
                refuse_tracking: false,
                ..Default::default()
            }
        );
        for damaged in [
            "{oops",
            r#"{"mullvad":true"#,
            r#"{"mullvad":true,"theme":"sepia"}"#,
            r#"{"mullvad":true,"cellSize":"huge"}"#,
            r#"{"mullvad":"yes"}"#,
        ] {
            std::fs::write(&path, damaged).unwrap();
            assert!(Settings::load(&path).is_err(), "{damaged}");
            // The next start must find it again instead of using the default settings.
            assert_eq!(std::fs::read_to_string(&path).unwrap(), damaged);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn refuses_a_proxy_host_that_could_add_options() {
        for host in [
            "10.64.0.1",
            "se-got-wg-socks5-001.relays.mullvad.net",
            "localhost",
        ] {
            assert!(is_proxy_host(host), "{host}");
        }
        for host in [
            "",
            "a b",
            "a\" --x",
            "a,direct://",
            "-x",
            "a:1",
            "a;b",
            "é.fr",
        ] {
            assert!(!is_proxy_host(host), "{host}");
        }
    }

    #[test]
    fn the_protections_are_on_until_the_user_says_otherwise() {
        let folder = folder("protections");
        let path = folder.join("settings.json");
        let load = |text: &str| {
            std::fs::write(&path, text).unwrap();
            Settings::load(&path).unwrap()
        };
        let former = load(r#"{ "blocker": false, "keptSites": ["example.com"] }"#);
        assert!(former.hold_typed && former.isolate_files && former.forget_sites);
        assert_eq!(former.sites_to_keep(), ["example.com"]);
        let kept = load(r#"{ "forgetSites": false }"#);
        assert_eq!(kept.sites_to_keep(), [EVERY_SITE]);
    }

    #[test]
    fn only_a_new_user_is_welcomed() {
        let folder = folder("welcome");
        let path = folder.join("settings.json");
        assert!(!Settings::load(&path).unwrap().welcomed);
        // The installer writes the chosen styles before the first opening.
        Settings::load(&path).unwrap().save(&path).unwrap();
        assert!(!Settings::load(&path).unwrap().welcomed);
        std::fs::write(&path, r#"{ "style": "simple" }"#).unwrap();
        assert!(Settings::load(&path).unwrap().welcomed);
    }
}
