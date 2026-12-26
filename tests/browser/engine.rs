//! What stays when the engine or the browser stops at a bad time.

use std::{fs, time::Duration};

use serde_json::json;

use crate::{
    harness::profile::{Profile, holders_of},
    server::{Answer::*, Site},
};

const KEPT: &str = "keptmark.localhost";

#[test]
fn an_engine_that_keeps_crashing_leaves_nothing() {
    let site = Site::start(&[("/crashmark", Cached("crashmark-content"))]);
    let address = site.url("/crashmark");
    let profile = Profile::new("", json!({ "language": "french" }));
    let mut browser = profile.start();
    let bookmark = json!({ "title": "B", "url": "https://bookmark.test/", "folder": "" });
    browser.send("add-bookmark", bookmark);
    browser.open(&address);
    for _ in 0..3 {
        browser.crash_engine();
        browser.wait_for_new_engine();
        browser.loaded(&address);
        assert_eq!(browser.get("S.bookmarks.length"), 1);
    }
    browser.crash_engine();
    // Already erased when the message appears: the user can leave it open.
    let message = browser.message();
    assert!(message.text().contains("WebView2 s’arrête sans cesse"));
    assert_eq!(holders_of(&profile.data(), "crashmark"), [""; 0]);
    assert!(!profile.data().join("engine").exists());
    message.close();
    browser.wait_for_failure();
}

#[test]
fn closing_during_the_start_leaves_no_engine_and_loses_no_kept_data() {
    let site = Site::start(&[("/s", Page("<title>S</title>"))]);
    let address = site.url_of(KEPT, "/s");
    let profile = Profile::new("", json!({ "keptSites": [KEPT] }));
    let browser = profile.start();
    let page = browser.open(&address);
    page.eval("localStorage.setItem('key', 'value'); document.cookie = 'a=b; max-age=99999'");
    browser.close();

    // The start erases, prepares the filters, then starts the engine: each step takes a few
    // milliseconds, and the window can be closed during any of them.
    for delay in (0..12).map(|count| count * count / 2) {
        profile.start_and_close(Duration::from_millis(delay));
        let names = fs::read_dir(profile.data()).unwrap();
        let leftovers = names
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.starts_with("engine."));
        assert_eq!(leftovers.collect::<Vec<_>>(), [""; 0], "after {delay} ms");
    }
    let browser = profile.start();
    let page = browser.open(&address);
    let stored = page.eval("[localStorage.getItem('key'), document.cookie]");
    assert_eq!(stored, json!(["value", "a=b"]));
    browser.close();
}
