//! Folders and language of the user.

use std::path::PathBuf;

use gtk::glib;

#[path = "../../../../src/platform/linux/shell.rs"]
#[allow(dead_code)]
mod shell;

pub use shell::{local_data_folder as local_data, prefers_dark, speaks_french};

/// Where the desktop looks for the applications of the user.
pub fn start_menu() -> Option<PathBuf> {
    Some(glib::user_data_dir().join("applications"))
}

pub fn desktop() -> Option<PathBuf> {
    glib::user_special_dir(glib::UserDirectory::Desktop)
        .or_else(|| Some(glib::home_dir().join("Desktop")))
}

/// Whether the files of the desktop folder are on the screen. GNOME does not show them, or only starts them after a
/// setting that nobody finds.
pub fn has_desktop_shortcuts() -> bool {
    let names = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    ["KDE", "XFCE", "X-Cinnamon", "MATE", "LXQt", "LXDE"]
        .iter()
        .any(|known| names.split(':').any(|name| name == *known))
        && desktop().is_some_and(|folder| folder.is_dir())
}
