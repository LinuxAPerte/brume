//! Applications that open the addresses a browser does not show, such as `mailto:`.

use gtk::gio::{self, prelude::*};

/// Longest address given to an application.
const MAX_ADDRESS: usize = 2048;

/// Addresses that read files, change the system or show code: no page may open them.
const REFUSED: &[&str] = &[
    "about",
    "admin",
    "apt",
    "appstream",
    "blob",
    "computer",
    "data",
    "file",
    "ghelp",
    "help",
    "info",
    "javascript",
    "man",
    "recent",
    "sftp",
    "smb",
    "snap",
    "trash",
    "view-source",
    "x-scheme-handler",
];

/// Tells whether an application opens this kind of address.
pub fn exists_for(address: &str) -> bool {
    application(address).is_some()
}

/// Name of the application that opens this kind of address.
pub fn name_for(address: &str) -> Option<String> {
    Some(application(address)?.display_name().into())
}

/// Gives an address to its application. No command line is written here: the system starts it.
pub fn open(address: &str) -> bool {
    application(address).is_some_and(|application| {
        application
            .launch_uris(&[address], gio::AppLaunchContext::NONE)
            .is_ok()
    })
}

/// The entry of the menu that the installer writes, and what it opens.
const ENTRY: &str = "brume.desktop";
const KINDS: [&str; 4] = [
    "x-scheme-handler/https",
    "x-scheme-handler/http",
    "text/html",
    "application/xhtml+xml",
];

fn is_brume(application: &gio::AppInfo) -> bool {
    application.id().is_some_and(|id| id == ENTRY)
}

fn brume() -> Option<gio::AppInfo> {
    let known = gio::AppInfo::all_for_type(KINDS[0]);
    known.into_iter().find(is_brume)
}

/// Tells whether the links of the other programs open in Brume. `None` when the desktop does not know it.
pub fn is_default_browser() -> Option<bool> {
    brume()?;
    let chosen = gio::AppInfo::default_for_type(KINDS[0], false);
    Some(chosen.is_some_and(|application| is_brume(&application)))
}

/// The person asked for it: each desktop has its own page for this choice, and some have none.
pub fn choose_browser() -> bool {
    brume().is_some_and(|brume| {
        KINDS
            .iter()
            .all(|kind| brume.set_as_default_for_type(kind).is_ok())
    })
}

fn application(address: &str) -> Option<gio::AppInfo> {
    gio::AppInfo::default_for_uri_scheme(scheme_of(address)?)
}

/// The scheme of an address that a page may open.
fn scheme_of(address: &str) -> Option<&str> {
    let (scheme, _) = address.split_once(':')?;
    let is_allowed = address.len() <= MAX_ADDRESS
        && !address.contains(|c: char| c.is_control() || c.is_whitespace())
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        && !REFUSED
            .iter()
            .any(|refused| scheme.eq_ignore_ascii_case(refused));
    is_allowed.then_some(scheme)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_cannot_reach_files_or_tools() {
        for address in [
            "file:///etc/passwd",
            "FILE:///etc/passwd",
            "admin:///etc/passwd",
            "apt:malware",
            "javascript:alert(1)",
            "mailto:a b",
            "mailto:a\nb",
            "-x:y",
            "no-scheme",
        ] {
            assert_eq!(scheme_of(address), None, "{address}");
        }
        assert_eq!(scheme_of("mailto:me@example.com"), Some("mailto"));
        assert_eq!(scheme_of("web+app:x"), Some("web+app"));
    }
}
