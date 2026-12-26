//! The user stays signed in on the sites whose data is kept. At each start, Brume writes a new file with their
//! cookies, by itself, and the engine must read it like its own.

use serde_json::{Value, json};

use crate::{
    harness::{Browser, profile::Profile},
    server::{Answer::Page, Site},
};

const KEPT: &str = "keptmark.localhost";
const ERASED: &str = "erasedmark.localhost";

/// Everything that the engine knows about the cookies, in an order that does not change.
fn cookies(browser: &Browser, address: &str) -> Vec<Value> {
    let answer = browser
        .page(address)
        .call("Network.getAllCookies", json!({}));
    let mut cookies = answer["cookies"].as_array().unwrap().clone();
    cookies.sort_by_key(|cookie| format!("{} {}", cookie["path"], cookie["name"]));
    cookies
}

/// Gives a cookie that scripts cannot read, like those of a session.
fn give(browser: &Browser, address: &str, name: &str, value: &str, path: &str) {
    let cookie = json!({ "url": address, "name": name, "value": value, "path": path,
        "httpOnly": true, "sameSite": "Lax", "priority": "High", "expires": 4_102_444_800_i64 });
    let answer = browser.page(address).call("Network.setCookie", cookie);
    assert_eq!(answer["success"], true, "{name}");
}

#[test]
fn a_session_outlives_many_starts() {
    let site = Site::start(&[("/", Page("<title>S</title>"))]);
    let (kept, erased) = (site.url_of(KEPT, "/"), site.url_of(ERASED, "/"));
    let profile = Profile::new("", json!({ "keptSites": [KEPT] }));
    let browser = profile.start();
    browser.open(&erased);
    give(&browser, &erased, "session", "theirs", "/");
    browser.open(&kept);
    give(&browser, &kept, "session", "turn-0", "/");
    // Larger than a page of the file, and enough lines for several pages.
    give(&browser, &kept, "long", &"x".repeat(4000), "/long");
    for number in 0..120 {
        let (name, path) = (format!("c{}", number % 7), format!("/{number}"));
        give(&browser, &kept, &name, &"y".repeat(number), &path);
    }
    let is_kept = |cookie: &Value| cookie["domain"] == KEPT;
    let mut expected = cookies(&browser, &kept);
    assert_eq!(expected.len(), 123);
    expected.retain(is_kept);
    assert_eq!(expected.len(), 122);
    browser.close();

    for turn in 1..=5 {
        let browser = profile.start();
        browser.open(&kept);
        assert_eq!(cookies(&browser, &kept), expected, "start {turn}");
        let session = format!("session=turn-{}", turn - 1);
        let last = site.requests().into_iter().rfind(|one| one.path == "/");
        assert_eq!(last.unwrap().cookies, Some(session), "start {turn}");

        // The site changes its session at each visit, forgets a cookie and gives another.
        give(&browser, &kept, "session", &format!("turn-{turn}"), "/");
        let old = json!({ "url": kept, "name": format!("c{turn}"), "path": format!("/{turn}") });
        browser.page(&kept).call("Network.deleteCookies", old);
        give(&browser, &kept, &format!("new{turn}"), "", "/new");
        expected = cookies(&browser, &kept);
        assert_eq!(expected.len(), 122, "start {turn}");
        browser.close();

        // Stopped without having changed anything: what the engine leaves then is another case.
        let browser = profile.start();
        browser.open(&kept);
        assert_eq!(cookies(&browser, &kept), expected, "again after {turn}");
        browser.kill();
    }
}
