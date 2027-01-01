mod kept;

use serde_json::json;

use super::*;
use crate::extensions::{adapt::adapt, package::from_file, samples::extension};

fn merged(more: Value) -> Value {
    let mut manifest = json!({"manifest_version": 3, "name": "Test", "version": "1.0"});
    manifest
        .as_object_mut()
        .unwrap()
        .append(&mut more.as_object().unwrap().clone());
    manifest
}

fn details(more: Value) -> Result<Details, Refusal> {
    read(&from_file(extension(&merged(more))).ok().unwrap(), "fr")
}

fn rights_of(more: Value) -> Rights {
    details(more).unwrap().rights
}

#[test]
fn what_brume_cannot_add_has_its_reason() {
    for (more, refusal) in [
        (json!({"manifest_version": 2}), Refusal::TooOld),
        (json!({"manifest_version": null}), Refusal::TooOld),
        (json!({"manifest_version": 4}), Refusal::Manifest),
        (
            json!({"manifest_version": 2, "theme": {"colors": {}}}),
            Refusal::Theme,
        ),
        (
            json!({"manifest_version": 2, "app": {"background": {}}}),
            Refusal::ChromeOs,
        ),
        (json!({"file_browser_handlers": []}), Refusal::ChromeOs),
        (
            json!({"permissions": ["storage", "vpnProvider"]}),
            Refusal::ChromeOs,
        ),
        (
            json!({"background": {"scripts": ["a.js"]}}),
            Refusal::OtherBrowser,
        ),
        (json!({"name": ""}), Refusal::Manifest),
        (json!({"name": "\u{202e}"}), Refusal::Manifest),
        (json!({"name": 1}), Refusal::Manifest),
        (json!({"name": "__MSG_none__"}), Refusal::Manifest),
        (json!({"version": "1.0b"}), Refusal::Manifest),
        (json!({"version": null}), Refusal::Manifest),
        (json!({"permissions": "tabs"}), Refusal::Manifest),
        (
            json!({"permissions": [{"fileSystem": ["write"]}]}),
            Refusal::Manifest,
        ),
        (json!({"host_permissions": [1]}), Refusal::Manifest),
        (json!({"content_scripts": {}}), Refusal::Manifest),
    ] {
        assert_eq!(details(more.clone()).err(), Some(refusal), "{more}");
    }
}

#[test]
fn a_permission_that_an_extension_lives_by_and_that_acts_on_brume_is_refused() {
    for name in ["debugger", "proxy", "webAuthenticationProxy"] {
        let refusal = Refusal::Permission(name.into());
        assert_eq!(
            details(json!({"permissions": ["storage", name]})).err(),
            Some(refusal)
        );
        assert!(
            details(json!({"optional_permissions": [name]})).is_ok(),
            "{name}"
        );
    }
    assert_eq!(
        details(json!({"automation": true})).err(),
        Some(Refusal::Permission("automation".into()))
    );
}

/// The engine gives what the written manifest asks for: this is the only thing that keeps an extension from it.
#[test]
fn the_engine_never_hears_of_what_acts_on_brume_nor_of_what_it_does_not_know() {
    for (names, limit) in [
        (&["nativeMessaging"][..], Limit::Programs),
        (
            &[
                "downloads",
                "downloads.open",
                "downloads.shelf",
                "downloads.ui",
            ],
            Limit::Downloads,
        ),
        (
            &["desktopCapture", "tabCapture", "pageCapture"],
            Limit::Recording,
        ),
        (
            &["browsingData", "contentSettings", "management", "privacy"],
            Limit::Control,
        ),
        (
            &["", "Tabs", "tabs ", "system.storage", "management.x", "gcm"],
            Limit::Unknown,
        ),
    ] {
        for name in names {
            let wanted =
                json!({"permissions": [name, "storage"], "optional_permissions": [name, "alarms"]});
            let mut package = from_file(extension(&merged(wanted))).ok().unwrap();
            let details = read(&package, "fr").unwrap();
            assert_eq!(details.limits, [limit], "{name}");
            assert_eq!(details.rights, Rights::default(), "{name}");
            adapt(&mut package).unwrap();
            let manifest = package.manifest();
            assert_eq!(manifest["permissions"], json!(["storage", "alarms"]));
            assert!(!manifest.contains_key("optional_permissions"));
        }
    }
}

/// `activeTab` gives nothing here: the button would do nothing. The card says that it has every page.
#[test]
fn an_extension_that_waits_for_its_button_has_every_page() {
    for (more, limits) in [
        (json!({}), &[Limit::EveryPage][..]),
        (
            json!({"host_permissions": ["https://a.example/"]}),
            &[Limit::EveryPage],
        ),
        (json!({"host_permissions": ["*://*/*"]}), &[]),
    ] {
        let mut wanted = more.clone();
        wanted["permissions"] = json!(["activeTab"]);
        let mut package = from_file(extension(&merged(wanted))).ok().unwrap();
        let details = read(&package, "fr").unwrap();
        assert_eq!(details.rights.list, [Right::AllPages], "{more}");
        assert_eq!(details.limits, limits, "{more}");
        adapt(&mut package).unwrap();
        let sites = package.manifest()["host_permissions"].as_array().unwrap();
        assert!(sites.contains(&"<all_urls>".into()), "{more}");
        let given = package.manifest()["permissions"].as_array().unwrap();
        assert!(given.contains(&"tabs".into()), "{more}");
        let mut untouched = from_file(extension(&merged(more.clone()))).ok().unwrap();
        adapt(&mut untouched).unwrap();
        let sites = untouched.manifest().get("host_permissions");
        assert_eq!(sites, more.get("host_permissions"));
        // The one that reads some sites only does not learn the addresses of the others.
        let given = untouched.manifest().get("permissions");
        let knows = given.is_some_and(|it| it.as_array().unwrap().contains(&"tabs".into()));
        assert_eq!(
            knows,
            more["host_permissions"] == json!(["*://*/*"]),
            "{more}"
        );
    }
}

#[test]
fn a_button_without_a_small_window_can_be_pressed() {
    assert_eq!(
        details(json!({"action": {}})).unwrap().popup.unwrap(),
        PRESS
    );
    assert_eq!(details(json!({})).unwrap().popup, None);
}

#[test]
fn an_extension_that_does_nothing_here_is_refused_by_its_identifier() {
    let manifest = merged(json!({"permissions": ["userScripts"]}));
    let manifest = manifest.as_object().unwrap();
    for id in DO_NOTHING {
        assert_eq!(check_kind(id, manifest), Err(Refusal::DoesNothing));
    }
    assert_eq!(check_kind(&"a".repeat(32), manifest), Ok(()));
    let details = details(json!({"permissions": ["userScripts"]})).unwrap();
    assert_eq!(details.limits, [Limit::UserScripts]);
    assert!(details.rights.list.is_empty());
}

#[test]
fn the_rights_go_from_the_strongest_to_the_weakest() {
    let rights = rights_of(json!({
        "permissions": ["notifications", "tabs", "storage", "webNavigation", "webRequest", "cookies", "history"],
        "host_permissions": ["https://b.example/*"],
        "content_scripts": [{"matches": ["https://*.a.example/*"]}, {"js": []}],
    }));
    assert_eq!(
        rights.list,
        [
            Right::Cookies,
            Right::Requests,
            Right::History,
            Right::Tabs,
            Right::SomePages,
            Right::Notifications
        ]
    );
    assert_eq!(rights.sites, ["*.a.example", "b.example"]);
    for more in [
        json!({"permissions": ["<all_urls>"]}),
        json!({"content_scripts": [{"matches": ["*://*/*"]}], "host_permissions": ["https://b.example/*"]}),
    ] {
        assert_eq!(
            rights_of(more),
            Rights {
                list: vec![Right::AllPages],
                sites: vec![]
            }
        );
    }
    assert_eq!(
        rights_of(json!({"permissions": ["storage", "chrome://favicon/"]})),
        Rights::default()
    );
}

/// The permissions of the extensions of `docs/extensions.md`, as their manifests write them.
#[test]
fn the_extensions_tried_have_the_rights_expected() {
    use Right::*;
    for (permissions, sites, wanted) in [
        (
            &["alarms", "fontSettings", "scripting", "storage"][..],
            "*://*/*",
            &[AllPages][..],
        ),
        (
            &[
                "activeTab",
                "alarms",
                "declarativeNetRequest",
                "offscreen",
                "scripting",
                "storage",
                "unlimitedStorage",
                "userScripts",
            ],
            "<all_urls>",
            &[AllPages, Blocking],
        ),
        (
            &[
                "activeTab",
                "alarms",
                "clipboardRead",
                "clipboardWrite",
                "contextMenus",
                "idle",
                "notifications",
                "offscreen",
                "scripting",
                "sidePanel",
                "storage",
                "tabs",
                "unlimitedStorage",
                "webNavigation",
                "webRequest",
                "webRequestAuthProvider",
            ],
            "https://*/*",
            &[
                AllPages,
                Requests,
                Tabs,
                ReadClipboard,
                WriteClipboard,
                Notifications,
            ],
        ),
        (
            &["scripting", "storage", "unlimitedStorage"],
            "https://*.youtube.com/*",
            &[SomePages],
        ),
        (&["storage"], "*://*.youtube.com/*", &[SomePages]),
        (
            &[
                "alarms",
                "contextMenus",
                "declarativeNetRequestWithHostAccess",
                "identity",
                "idle",
                "offscreen",
                "scripting",
                "sidePanel",
                "storage",
                "tabs",
                "unlimitedStorage",
                "webNavigation",
                "webRequest",
                "webRequestBlocking",
            ],
            "<all_urls>",
            &[AllPages, Requests, Tabs, Blocking],
        ),
        (
            &[
                "activeTab",
                "alarms",
                "contextMenus",
                "scripting",
                "storage",
            ],
            "https://a.example/",
            &[AllPages],
        ),
    ] {
        let rights = rights_of(json!({"permissions": permissions, "host_permissions": [sites]}));
        assert_eq!(rights.list, wanted, "{permissions:?}");
    }
}
