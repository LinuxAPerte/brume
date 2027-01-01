//! Known folders, default applications, colours and language of the desktop.

use std::{
    fs,
    path::{Path, PathBuf},
};

use gtk::{
    gio::{self, prelude::*},
    glib,
};

/// Longest time left to another program to answer, in milliseconds.
const PATIENCE: i32 = 2000;
const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const SETTINGS: &str = "org.freedesktop.portal.Settings";
const APPEARANCE: &str = "org.freedesktop.appearance";
const COLORS: &str = "color-scheme";
const DARK: u32 = 1;

/// Whether the desktop is shown in French, the only other language of the browser.
pub fn speaks_french() -> bool {
    glib::language_names()
        .first()
        .is_some_and(|name| name.starts_with("fr"))
}

/// The language of the desktop, written like the sites do. The engine alone would read the locale, which is not
/// always installed, and forgets `LANGUAGE`: Brume would not speak like the rest of the desktop.
pub fn language() -> String {
    let names = glib::language_names();
    tag(names.first().map_or("", |name| name))
}

/// A desktop without a language would be known among all the others by the `C` that the engine then sends.
fn tag(name: &str) -> String {
    let name = name.split(['.', '@']).next().unwrap_or_default();
    match name {
        "" | "C" | "POSIX" => "en-US".to_owned(),
        name => name.replace('_', "-"),
    }
}

pub fn local_data_folder() -> Option<PathBuf> {
    Some(glib::user_data_dir())
}

/// Where the other browsers keep their data.
pub fn home_folder() -> PathBuf {
    glib::home_dir()
}

/// Each desktop has its own font. The one of Brume takes its place.
pub fn letters() -> &'static [Vec<u8>] {
    &[]
}

pub fn downloads_folder() -> Option<PathBuf> {
    let folder = glib::user_special_dir(glib::UserDirectory::Downloads)
        .unwrap_or_else(|| glib::home_dir().join("Downloads"));
    // Not every desktop makes one. A file that cannot be written says so later.
    let _ = fs::create_dir(&folder);
    Some(folder)
}

/// Opens a file with its default application.
pub fn open(path: &Path) -> bool {
    let address = gio::File::for_path(path).uri();
    gio::AppInfo::launch_default_for_uri(&address, gio::AppLaunchContext::NONE).is_ok()
}

/// Shows a file selected in the file manager, or its folder when the file manager cannot select it.
pub fn reveal(path: &Path) -> bool {
    let address = gio::File::for_path(path).uri();
    let shown = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).and_then(|bus| {
        bus.call_sync(
            Some("org.freedesktop.FileManager1"),
            "/org/freedesktop/FileManager1",
            "org.freedesktop.FileManager1",
            "ShowItems",
            Some(&(vec![address.as_str()], "").to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            PATIENCE,
            gio::Cancellable::NONE,
        )
    });
    shown.is_ok() || path.parent().is_some_and(open)
}

/// Tells whether the desktop asks applications for a dark theme.
pub fn prefers_dark() -> bool {
    let answer = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).and_then(|bus| {
        bus.call_sync(
            Some(PORTAL),
            PORTAL_PATH,
            SETTINGS,
            "Read",
            Some(&(APPEARANCE, COLORS).to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            PATIENCE,
            gio::Cancellable::NONE,
        )
    });
    // The value comes inside two boxes.
    answer
        .ok()
        .and_then(|answer| answer.child_value(0).as_variant())
        .map(|value| value.as_variant().unwrap_or(value))
        .and_then(|value| value.get::<u32>())
        == Some(DARK)
}

pub fn saves_energy() -> bool {
    false
}

/// Tells whether the user turned the animations of the desktop off.
pub fn prefers_stillness() -> bool {
    gtk::Settings::default().is_some_and(|settings| !settings.is_gtk_enable_animations())
}

/// Calls `changed` each time the desktop goes from light to dark or back, or starts or stops its animations.
pub(super) fn when_look_changes(changed: impl Fn() + Clone + 'static) {
    if let Some(settings) = gtk::Settings::default() {
        let changed = changed.clone();
        settings.connect_gtk_enable_animations_notify(move |_| changed());
    }
    let done = move |bus: Result<gio::DBusConnection, glib::Error>| {
        let Ok(bus) = bus else { return };
        // Kept as long as the program runs, like the window that listens.
        #[allow(deprecated)]
        bus.signal_subscribe(
            Some(PORTAL),
            Some(SETTINGS),
            Some("SettingChanged"),
            Some(PORTAL_PATH),
            Some(APPEARANCE),
            gio::DBusSignalFlags::NONE,
            move |_, _, _, _, _, _| changed(),
        );
    };
    gio::bus_get(gio::BusType::Session, gio::Cancellable::NONE, done);
}

#[cfg(test)]
mod tests {
    use super::tag;

    #[test]
    fn a_language_is_written_like_the_sites_do() {
        for (name, expected) in [
            ("fr_FR.UTF-8", "fr-FR"),
            ("fr", "fr"),
            ("sr_RS@latin", "sr-RS"),
            ("C.UTF-8", "en-US"),
            ("C", "en-US"),
            ("POSIX", "en-US"),
            ("", "en-US"),
        ] {
            assert_eq!(tag(name), expected, "{name}");
        }
    }
}
