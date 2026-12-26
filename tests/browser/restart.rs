use std::fs;

use serde_json::json;

use crate::{
    harness::profile::Profile,
    server::{Answer::*, Site},
};

/// The identifiers are only valid for one session.
const BOOKMARKS: &str = "S.bookmarks.map(({ id, ...bookmark }) => bookmark)";

#[test]
fn only_bookmarks_and_settings_survive() {
    let site = Site::start(&[
        ("/a", Page("<title>A</title>")),
        ("/b", Page("<title>B</title>")),
        ("/file", File),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let bookmark = |title: &str, folder: &str| {
        let url = format!("https://example.test/{folder}?a=1&b=2");
        json!({ "title": title, "url": url, "folder": folder })
    };
    browser.send("add-bookmark", bookmark("Un <b> & \"é\"", "folder"));
    browser.send("add-bookmark", bookmark("Second", ""));
    browser.send("add-bookmark", bookmark("Third", ""));
    let ids = browser.get("S.bookmarks.map((bookmark) => bookmark.id)");
    let mut changed = bookmark("Changed", "other");
    changed["id"] = ids[1].clone();
    browser.send("edit-bookmark", changed);
    browser.send("move-bookmark", json!({ "id": ids[1], "index": 0 }));
    browser.send("remove-bookmark", json!({ "id": ids[2] }));

    browser.set("tabLayout", json!("horizontal"));
    browser.set("theme", json!("dark"));
    browser.set("cleanLinks", json!(false));
    for list in ["unblocked", "kept", "http"] {
        let site = format!("{list}.test");
        browser.send(
            "set-site",
            json!({ "site": site, "list": list, "included": true }),
        );
    }
    browser.send(
        "set-permission",
        json!({ "origin": "https://example.test", "permission": "camera", "allow": false }),
    );
    let bookmarks = browser.get(BOOKMARKS);
    let titles = browser.get("S.bookmarks.map((bookmark) => bookmark.title)");
    assert_eq!(titles, json!(["Changed", "Un <b> & \"é\""]));
    let settings = browser.get("S.settings");
    assert_eq!(settings["tabLayout"], "horizontal");
    assert_eq!(settings["keptSites"], json!(["kept.test"]));

    browser.open(&site.url("/a"));
    browser.run("zoom-in");
    browser.open_tab(&site.url("/b"));
    browser.run("close-tab");
    browser.until("S.tabs.canReopen");
    browser.send("navigate", json!({ "input": site.url("/file") }));
    browser.until("S.downloads[0]?.state === 'done'");
    browser.close();

    let mut names: Vec<_> = fs::read_dir(profile.data())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["blocker", "bookmarks.json", "settings.json"]);

    let browser = profile.start();
    assert_eq!(browser.get(BOOKMARKS), bookmarks);
    assert_eq!(browser.get("S.settings"), settings);
    assert_eq!(browser.get("S.tabs.list.length"), 1);
    assert_eq!(browser.get("S.page.kind"), "new-tab");
    assert_eq!(browser.get("S.tabs.canReopen"), false);
    assert_eq!(browser.get("S.downloads"), json!([]));
    browser.open(&site.url("/a"));
    assert_eq!(browser.get("S.page.zoom"), 100);
    assert_eq!(browser.get("S.page.canGoBack"), false);
    browser.close();
}
