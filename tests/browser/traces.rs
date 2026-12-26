use std::fs;

use serde_json::json;

use crate::{
    harness::{
        Browser,
        profile::{Profile, holders_of},
    },
    server::{Answer::*, Site},
};

/// Part of every address, title and text seen during the session.
const MARK: &str = "secretplace";

fn visit(browser: &Browser, site: &Site) {
    let address = |path: &str| site.url_of("secretplace.localhost", path);
    browser.open(&address("/secretplace")).click("#link");
    browser.loaded(&address("/secretplace-link?q=secretplace"));
    browser.send("navigate", json!({ "input": address("/secretplace-cut") }));
    browser.problem();
    assert_eq!(
        browser.start_again(Some(&address("/secretplace-again"))),
        Some(0)
    );
    browser.loaded(&address("/secretplace-again"));
    browser.run("close-tab");
    browser.until("S.tabs.list.length === 1");
}

#[test]
fn visited_addresses_are_not_written() {
    let site = Site::start(&[
        (
            "/secretplace",
            Page(
                "<title>secretplace</title><a id=link href='/secretplace-link?q=secretplace'>x</a>",
            ),
        ),
        ("/secretplace-link", Page("<title>secretplace</title>")),
        ("/secretplace-again", Page("<title>secretplace</title>")),
        ("/secretplace-cut", HangUp),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    visit(&browser, &site);
    browser.kill();
    // The engine keeps a history until the end: the search finds it when nothing erases it.
    assert_ne!(holders_of(&profile.data(), MARK), [""; 0]);

    let browser = profile.start();
    visit(&browser, &site);
    browser.close();
    assert_eq!(holders_of(&profile.data(), MARK), [""; 0]);
    for output in [profile.output(), profile.second_output()] {
        let text = fs::read_to_string(output).unwrap();
        assert!(!text.contains(MARK), "{text}");
    }
}

#[test]
fn the_icon_of_a_bookmark_leaves_with_its_address() {
    let site = Site::start(&[
        ("/a", Page("<title>A</title><link rel=icon href=/icon.png>")),
        ("/icon.png", Image),
    ]);
    let profile = Profile::new("", json!({}));
    let icons = || fs::read_dir(profile.data().join("icons")).unwrap().count();
    let browser = profile.start();
    browser.open(&site.url("/a"));
    browser.until("S.tabs.list[0].icon");
    let bookmark = |url: &str| json!({ "title": "A", "url": url, "folder": "" });
    let mut other = bookmark("https://other.test/");
    for _ in 0..2 {
        browser.send("add-bookmark", bookmark(&site.url("/a")));
    }
    assert_eq!(icons(), 1);
    // The second bookmark still needs it.
    for (index, left) in [(0, 1), (1, 0)] {
        other["id"] = browser.get(&format!("S.bookmarks[{index}].id"));
        browser.send("edit-bookmark", other.clone());
        assert_eq!(icons(), left);
    }
    browser.close();
}
