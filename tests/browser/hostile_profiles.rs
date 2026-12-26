//! Profiles of other browsers made to harm the user, and what an interrupted import leaves.

use std::fs;

use serde_json::json;

use crate::{
    harness::{Browser, profile::Profile},
    import::{confirm, cookies, firefox, preview},
    server::{Answer::Page, Site},
};

const CHOSEN: &str = "ann-example.com";

/// A cookie that the user already has, for this host and the ones below it.
fn give(browser: &Browser, page: &str, name: &str, domain: &str) {
    let cookie = json!({ "name": name, "value": "ours", "domain": domain, "path": "/",
        "expires": 4_102_444_800_i64, "secure": true });
    let answer = browser.page(page).call("Network.setCookie", cookie);
    assert_eq!(answer["success"], true);
}

#[test]
fn cookies_only_reach_the_chosen_site() {
    let site = Site::start(&[("/", Page("<title>A</title>"))]);
    let page = site.url("/");
    // The engine reads a host until one of these characters, and keeps what comes before.
    let mut hosts: Vec<_> = [
        "\0", "/", "?", "#", "\\", ":443/", "%00", "\t", ";", " ", "@",
    ]
    .iter()
    .flat_map(|cut| ["", "."].map(|point| format!("{point}bank-example.com{cut}.{CHOSEN}")))
    .collect();
    hosts.extend([".com", ".co.uk", "co.uk", ".github.io"].map(str::to_owned));
    let mut rows: Vec<_> = hosts
        .iter()
        .map(|host| ("planted", "theirs", host.as_str(), true))
        .collect();
    rows.extend([
        ("session", "theirs", ".ANN-Example.com", true),
        ("session\0x", "theirs", ".ann-example.com", true),
        ("cut\0x", "theirs", CHOSEN, true),
        ("value", "theirs; domain=bank-example.com", CHOSEN, true),
        ("new", "theirs", "WWW.Ann-Example.com", true),
        // The engine refuses the first name for a host with a point, and says nothing.
        ("__Host-login", "theirs", ".ann-example.com", true),
        ("own", "theirs", "brume.invalid", true),
    ]);
    let profile = Profile::new("", json!({}));
    firefox(&profile, &rows);
    let browser = profile.start();
    browser.open(&page);
    give(&browser, &page, "session", ".ann-example.com");
    let before = cookies(&browser, &page);

    preview(&browser);
    let shown = browser.get("S.import.step.preview.sites.map((row) => row.site)");
    assert_eq!(shown, json!([CHOSEN]));
    let every_site = [
        CHOSEN,
        "bank-example.com",
        "brume.invalid",
        "com",
        "co.uk",
        "github.io",
    ];
    let summary = confirm(&browser, &every_site);
    assert_eq!(summary["cookies"], 1);
    let mut after = before.clone();
    after.push("new theirs www.ann-example.com None true true".to_owned());
    after.sort();
    assert_eq!(cookies(&browser, &page), after);

    browser.send("import", json!({ "step": "undo", "id": summary["id"] }));
    browser.until("S.import.records.length === 0");
    crate::harness::wait_until("the cookie is gone", || cookies(&browser, &page) == before);
    browser.close();
}

#[test]
fn the_copies_of_an_interrupted_import_are_deleted() {
    let profile = Profile::new("", json!({}));
    let copies = profile.data().join("import");
    fs::create_dir_all(&copies).unwrap();
    fs::write(copies.join("places.sqlite"), "history").unwrap();
    let browser = profile.start();
    assert!(!copies.exists());
    browser.close();
}
