//! What each permission of a manifest gives, and what Brume does with it.

use super::{Limit, Right};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Meaning {
    Gives(Right),
    /// Nothing that has to be told before adding the extension.
    Nothing,
    Limited(Limit),
    /// Acts on Brume itself or on the computer. It is taken out of the manifest, so the engine never gives it, and
    /// `shim/stand-ins.js` answers instead.
    TakenOut(Limit),
    /// The extension is made for this, which would leave the Mullvad mode or drive the pages. Without it, it would only seem
    /// to protect.
    Refused,
    ChromeOs,
}

/// All the permissions that Brume accepts or explains. The ones that are missing here are refused.
const PERMISSIONS: &[(Meaning, &[&str])] = &[
    (Meaning::Gives(Right::Cookies), &["cookies"]),
    (
        Meaning::Gives(Right::Requests),
        &[
            "declarativeNetRequestFeedback",
            "webRequest",
            "webRequestAuthProvider",
            "webRequestBlocking",
        ],
    ),
    // `favicon` gives the icon of a site only if it was visited.
    (
        Meaning::Gives(Right::History),
        &["favicon", "history", "sessions", "topSites"],
    ),
    (Meaning::Gives(Right::Tabs), &["tabs", "webNavigation"]),
    (Meaning::Gives(Right::ReadClipboard), &["clipboardRead"]),
    (Meaning::Gives(Right::Location), &["geolocation"]),
    (
        Meaning::Gives(Right::Blocking),
        &[
            "declarativeNetRequest",
            "declarativeNetRequestWithHostAccess",
        ],
    ),
    (Meaning::Gives(Right::WriteClipboard), &["clipboardWrite"]),
    (Meaning::Gives(Right::Notifications), &["notifications"]),
    (
        Meaning::Nothing,
        &[
            "alarms",
            // The bookmarks and the reading list of the engine, always empty. Those of the user are in Brume.
            "bookmarks",
            "readingList",
            "contextMenus",
            "declarativeContent",
            "fontSettings",
            "identity",
            "idle",
            "offscreen",
            "power",
            // Only on the sites that the extension can read anyway.
            "scripting",
            "search",
            "sidePanel",
            "storage",
            "system.cpu",
            "system.display",
            "system.memory",
            "tabGroups",
            "tts",
            "unlimitedStorage",
        ],
    ),
    (Meaning::Limited(Limit::UserScripts), &["userScripts"]),
    // The engine never grants it: nobody clicks a button of its own. See `ACTIVE_TAB`.
    (Meaning::Limited(Limit::EveryPage), &[ACTIVE_TAB]),
    (Meaning::TakenOut(Limit::Programs), &["nativeMessaging"]),
    (
        // The engine would write the files without the checks of Brume.
        Meaning::TakenOut(Limit::Downloads),
        &[
            "downloads",
            "downloads.open",
            "downloads.shelf",
            "downloads.ui",
        ],
    ),
    (
        Meaning::TakenOut(Limit::Recording),
        &["desktopCapture", "pageCapture", "tabCapture"],
    ),
    (
        // `management` could turn the blocker off.
        Meaning::TakenOut(Limit::Control),
        &["browsingData", "contentSettings", "management", "privacy"],
    ),
    (
        Meaning::Refused,
        &["debugger", "proxy", "webAuthenticationProxy"],
    ),
    (
        Meaning::ChromeOs,
        &[
            "audio",
            "certificateProvider",
            "documentScan",
            "enterprise.deviceAttributes",
            "enterprise.hardwarePlatform",
            "enterprise.networkingAttributes",
            "enterprise.platformKeys",
            "fileBrowserHandler",
            "fileSystemProvider",
            "input",
            "loginState",
            "platformKeys",
            "printing",
            "printingMetrics",
            "vpnProvider",
            "wallpaper",
        ],
    ),
];

/// In Chrome, a click on the button of an extension gives it the page in use, and this one only. Brume cannot give one page: it
/// gives all of them, and says so.
pub const ACTIVE_TAB: &str = "activeTab";

/// Tells whether the engine must not even hear of this permission. The ones that Brume does not know are among them.
pub fn is_taken_out(permission: &str) -> bool {
    let is_place = permission == "<all_urls>" || permission.contains("://");
    !is_place && matches!(meaning(permission), None | Some(Meaning::TakenOut(_)))
}

/// Tells whether an extension can have it without a word.
pub fn is_harmless(permission: &str) -> bool {
    meaning(permission) == Some(Meaning::Nothing)
}

pub fn meaning(permission: &str) -> Option<Meaning> {
    let mut rows = PERMISSIONS.iter();
    let (meaning, _) = rows.find(|(_, names)| names.contains(&permission))?;
    Some(*meaning)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_permission_has_one_meaning() {
        let mut names: Vec<_> = PERMISSIONS.iter().flat_map(|(_, names)| *names).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
        assert_eq!(meaning("Management"), None);
        assert_eq!(meaning("downloads."), None);
    }
}
