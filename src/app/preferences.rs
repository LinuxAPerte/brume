//! Changes of the settings asked by the interface.

use serde::Deserialize;

use super::{App, address};
use crate::{
    platform::dialogs,
    storage::{
        searching,
        settings::{
            BarButton, BookmarksBar, CellSize, CloseForgotten, Language, Letters, MemorySaver,
            ReaderSize, ReaderTone, SearchEngine, SiteIcons, Style, TabLayout, Theme, is_accent,
            is_proxy_host,
        },
    },
};

/// Lists of sites that the user can edit.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum SiteList {
    Unblocked,
    Kept,
    Http,
    Awake,
    Veiled,
    Turbo,
}

/// Change of one setting.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub(super) enum Change {
    /// Also the first time that this style is asked for.
    Style(Style),
    /// Offers a style that was not chosen at the installation.
    AddStyle(Style),
    Accent(String),
    TabHeight(u8),
    Glass(u8),
    ReaderSize(ReaderSize),
    ReaderTone(ReaderTone),
    BarButton {
        button: BarButton,
        shown: bool,
    },
    CellSize(CellSize),
    Letters(Letters),
    SiteIcons(SiteIcons),
    KeepGroups(bool),
    OfferReopen(bool),
    ReopenTabs(bool),
    OfferGroups(bool),
    OfferOpenTab(bool),
    HoverPreview(bool),
    FastBars(bool),
    TabLayout(TabLayout),
    SidebarCollapsed(bool),
    BookmarksBar(BookmarksBar),
    BookmarkNames(bool),
    Welcomed(bool),
    Theme(Theme),
    Language(Language),
    SearchEngine(SearchEngine),
    /// The address of the user, which is then the one in use.
    SearchAddress(String),
    Blocker(bool),
    HideBanners(bool),
    RefuseTracking(bool),
    HoldTyped(bool),
    IsolateFiles(bool),
    ForgetSites(bool),
    HttpsOnly(bool),
    CleanLinks(bool),
    MemorySaver(MemorySaver),
    CloseForgotten(CloseForgotten),
    AskDownloadFolder(bool),
    UpdateCheck(bool),
    ExtensionUpdates(bool),
    Mullvad(bool),
    Proxy {
        host: String,
        port: u16,
    },
}

impl App {
    pub(super) fn choose_download_folder(&mut self) {
        let remote = self.queue.remote();
        dialogs::ask(&self.window, dialogs::FileDialog::Folder, move |path| {
            if path.is_some() {
                remote.run(move |app| {
                    app.settings.download_folder = path;
                    app.save_settings();
                    // One view is enough. Without any, the next one receives the folder.
                    let mut views = app.tabs.iter().filter_map(|tab| tab.view.as_ref());
                    if let Some(view) = views.next() {
                        app.apply_download_folder(view);
                    }
                });
            }
        });
    }

    /// Asks first when the change would interrupt the downloads.
    pub(super) fn change_setting(&mut self, change: Change) {
        if let Change::Proxy { host, port } = &change
            && (!is_proxy_host(host) || *port == 0)
        {
            return self.toast("proxy-refused");
        }
        if let Change::SearchAddress(address) = &change
            && !searching::is_address(address)
        {
            return self.toast("search-refused");
        }
        if let Change::Accent(colour) = &change
            && !is_accent(colour)
        {
            return;
        }
        if self.restarts_engine(&change) && self.downloads.running() > 0 {
            self.questions.change = Some(change);
            return self.open_panel("question");
        }
        self.apply_setting(change);
    }

    pub(super) fn answer_restarting(&mut self, accept: bool) {
        if let Some(change) = self.questions.change.take()
            && accept
        {
            self.apply_setting(change);
        }
    }

    /// The engine only reads these settings when it starts.
    fn restarts_engine(&self, change: &Change) -> bool {
        let settings = &self.settings;
        match change {
            Change::Language(language) => settings.language != *language,
            Change::Mullvad(on) => settings.mullvad != *on,
            Change::Proxy { host, port } => {
                settings.mullvad && (&settings.proxy_host, &settings.proxy_port) != (host, port)
            }
            _ => false,
        }
    }

    pub(super) fn apply_setting(&mut self, change: Change) {
        let restarts_engine = self.restarts_engine(&change);
        match change {
            Change::Style(style) => {
                self.settings.show_in(style);
                if style == Style::Cells && self.settings.fast_bars {
                    self.stop_drawing_bars();
                }
                self.apply_theme();
                self.size_interface();
            }
            Change::AddStyle(style) => {
                self.settings.styles.insert(style);
            }
            Change::Accent(colour) => self.settings.accent = colour,
            Change::TabHeight(height) => self.settings.set_tab_height(height),
            Change::Glass(tint) => self.settings.set_glass(tint),
            Change::ReaderSize(size) => self.settings.reader_size = size,
            Change::ReaderTone(tone) => self.settings.reader_tone = tone,
            Change::BarButton { button, shown } => {
                if shown {
                    self.settings.bar_buttons.insert(button);
                } else {
                    self.settings.bar_buttons.remove(&button);
                }
            }
            Change::CellSize(size) => {
                self.settings.cell_size = size;
                self.size_interface();
            }
            Change::Letters(letters) => self.settings.letters = letters,
            Change::SiteIcons(icons) => self.settings.site_icons = icons,
            Change::OfferGroups(offers) => {
                self.settings.offer_groups = offers;
                self.loose_refused = 0;
            }
            Change::OfferOpenTab(offers) => self.settings.offer_open_tab = offers,
            Change::HoverPreview(shows) => self.settings.hover_preview = shows,
            Change::FastBars(draws) => self.settings.fast_bars = draws,
            Change::KeepGroups(keep) => {
                self.settings.keep_groups = keep;
                if !keep {
                    self.forget_groups();
                }
            }
            Change::OfferReopen(offers) => {
                self.settings.offer_reopen = offers;
                self.forget_unwanted_session();
            }
            Change::ReopenTabs(is_on) => {
                self.settings.reopen_tabs = is_on;
                self.forget_unwanted_session();
            }
            Change::TabLayout(layout) => self.settings.tab_layout = layout,
            Change::BookmarksBar(place) => self.settings.bookmarks_bar = place,
            Change::BookmarkNames(shown) => self.settings.bookmark_names = shown,
            Change::SidebarCollapsed(collapsed) => self.settings.sidebar_collapsed = collapsed,
            Change::Welcomed(is_done) => {
                self.settings.welcomed = is_done;
                self.settings.arrived = env!("CARGO_PKG_VERSION").into();
            }
            Change::Theme(theme) => {
                self.settings.theme = theme;
                self.apply_theme();
            }
            Change::Language(language) => self.settings.language = language,
            Change::HoldTyped(is_on) => self.settings.hold_typed = is_on,
            Change::IsolateFiles(is_on) => self.settings.isolate_files = is_on,
            Change::ForgetSites(is_on) => self.settings.forget_sites = is_on,
            Change::SearchEngine(engine) => self.settings.search_engine = engine,
            Change::SearchAddress(address) => {
                self.settings.search_address = address;
                self.settings.search_engine = SearchEngine::Own;
            }
            Change::Blocker(on) => {
                self.settings.blocker = on;
                self.configure_blocker();
                self.update_filters_if_due();
            }
            Change::HideBanners(on) => {
                self.settings.hide_banners = on;
                self.update_filters_if_due();
            }
            Change::RefuseTracking(on) => {
                self.settings.refuse_tracking = on;
                self.configure_blocker();
            }
            Change::HttpsOnly(on) => {
                self.settings.https_only = on;
                self.apply_https_rules();
                self.configure_blocker();
            }
            Change::CleanLinks(on) => {
                self.settings.clean_links = on;
                self.configure_blocker();
            }
            // The next look at the tabs applies these two.
            Change::MemorySaver(mode) => self.settings.memory_saver = mode,
            Change::CloseForgotten(after) => self.settings.close_forgotten = after,
            Change::AskDownloadFolder(ask) => self.settings.ask_download_folder = ask,
            Change::UpdateCheck(on) => {
                self.settings.update_check = on;
                self.look_for_version_if_due();
            }
            Change::ExtensionUpdates(on) => {
                self.settings.extension_updates = on;
                #[cfg(windows)]
                self.update_extensions_if_due();
            }
            Change::Mullvad(on) => self.settings.mullvad = on,
            Change::Proxy { host, port } => {
                self.settings.proxy_host = host;
                self.settings.proxy_port = port;
            }
        }
        self.save_settings();
        if restarts_engine {
            self.restart_engine();
        }
    }

    pub(super) fn set_site(&mut self, site: &str, list: SiteList, included: bool) {
        let Some(site) = address::site_from_input(site) else {
            return self.toast("site-refused");
        };
        let sites = match list {
            SiteList::Unblocked => &mut self.settings.unblocked_sites,
            SiteList::Kept => &mut self.settings.kept_sites,
            SiteList::Http => &mut self.settings.http_sites,
            SiteList::Awake => &mut self.settings.awake_sites,
            SiteList::Veiled => &mut self.settings.veiled_sites,
            SiteList::Turbo => &mut self.settings.turbo_sites,
        };
        if included {
            sites.insert(site);
        } else {
            sites.remove(&site);
        }
        self.save_settings();
        match list {
            SiteList::Unblocked | SiteList::Turbo => self.configure_blocker(),
            SiteList::Http => {
                self.apply_https_rules();
                self.configure_blocker();
            }
            SiteList::Kept | SiteList::Awake | SiteList::Veiled => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_interface_names_a_change_like_its_setting() {
        let settings = json!(crate::storage::settings::Settings::default());
        for (name, values) in [
            ("cellSize", &["fine", "normal", "large"][..]),
            ("letters", &["readable", "cells"]),
            ("siteIcons", &["cells", "original"]),
            ("closeForgotten", &["never", "day", "week", "month"]),
        ] {
            assert!(settings[name].is_string(), "{name}");
            for value in values {
                let change = serde_json::from_value::<Change>(json!({ name: value }));
                assert!(change.is_ok(), "{name}: {value}");
            }
            assert!(serde_json::from_value::<Change>(json!({ name: "other" })).is_err());
        }
    }
}
