use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    harness::{profile::Profile, wait_for},
    sealed::{self, EMAIL},
    server::{Answer::*, Site},
};

const OPENER: &str =
    "<title>O</title><button id=open onclick=\"window.open('/window')\">x</button>";

#[test]
fn only_a_click_opens_a_window() {
    let site = Site::start(&[
        ("/opener", Page(OPENER)),
        (
            "/popup",
            Page("<title>P</title><script>open('/window')</script>"),
        ),
        ("/window", Page("<title>W</title>")),
    ]);
    let window = site.url("/window");
    let profile = Profile::new("", json!({}));
    let browser = profile.start();

    browser.open(&site.url("/popup"));
    browser.until("S.page.blockedWindow");
    assert_eq!(browser.get("S.page.blockedWindow"), window);
    assert_eq!(browser.get("S.tabs.list.length"), 1);
    assert_eq!(site.count("/window"), 0);
    // The answer was about another window, which the page has just replaced.
    let late = json!({ "open": true, "address": site.url("/former") });
    browser.send("open-blocked-window", late);
    let state = browser.get("[S.page.blockedWindow, S.tabs.list.length]");
    assert_eq!(state, json!([window, 1]));
    browser.send(
        "open-blocked-window",
        json!({ "open": true, "address": window }),
    );
    browser.loaded(&window);
    browser.run("close-tab");
    browser.until("S.tabs.list.length === 1");

    browser.open(&site.url("/opener")).click("#open");
    // The two pages keep the link that login windows need.
    let opened = browser.loaded(&window);
    assert_eq!(opened.eval("opener !== null"), true);
    assert_eq!(browser.get("S.tabs.list.length"), 2);
    opened.eval("setTimeout(close) && 0");
    browser.until("S.tabs.list.length === 1 && S.page.title === 'O'");
    assert_eq!(browser.get("S.page.blockedWindow"), json!(null));
    browser.close();
}

#[test]
fn a_page_cannot_write_in_the_notice() {
    const LURES: &[&str] = &[
        "about:blank#Your-bank-asks-you-to-call",
        "data:text/html,Your-bank-asks-you-to-call",
    ];
    let page =
        "<title>L</title><script>open(decodeURIComponent(location.search.slice(1)))</script>";
    let site = Site::start(&[("/lure", Page(page))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    for lure in LURES {
        browser.open(&site.url(&format!("/lure?{lure}").replace('#', "%23")));
        browser.until("S.page.blockedWindow");
        let notice = if browser.is_native() {
            let shown = wait_for("the notice", || browser.part("Notice"));
            shown["name"].as_str().unwrap().to_owned()
        } else {
            browser.until("document.querySelector('.docked-notice')");
            let shown = browser.get("document.querySelector('.docked-notice').innerText");
            shown.as_str().unwrap().to_owned()
        };
        assert!(
            notice.contains("a page that comes from no site"),
            "{notice}"
        );
        assert!(!notice.contains("bank"), "{notice}");
        // Brume would open it without the checks of the engine.
        let has_button = if browser.is_native() {
            assert!(browser.has_part("CloseBlocked"));
            browser.has_part("OpenBlocked")
        } else {
            browser.get("Boolean(document.querySelector('.docked-notice [data-gives]'))") == true
        };
        assert!(!has_button);
        browser.send("open-blocked-window", json!({ "open": true }));
        browser.until("!S.page.blockedWindow");
        assert_eq!(browser.get("S.tabs.list.length"), 1);
    }
    browser.close();
}

#[test]
fn a_window_opened_by_a_page_is_protected_like_a_tab() {
    let other = Site::start(&[]);
    let html = "<input id=field type=email><script>
        field.addEventListener('input', () => { post('/raw', field.value); post('/ping', '1'); });
        </script>";
    let site = Site::start(&[
        ("/opener", Page(OPENER)),
        ("/window", Page(sealed::page(&other, html))),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/opener")).click("#open");
    browser.until("S.tabs.list.length === 2 && S.page.title === 'P'");
    let window = browser.page(&site.url("/window"));
    // The time that a user needs to see the window and to find the field. What is typed at the very moment
    // when it opens can leave, on a busy computer.
    thread::sleep(Duration::from_secs(1));
    sealed::type_in(&window, "#field", EMAIL);
    browser.until("S.page.sealed.length");
    assert_eq!(sealed::received(&other), [""; 0]);
    browser.close_with_a_text();
}
