//! When each step comes. Here a page is stopped after it would be closed, as with the ordinary settings.

use std::{thread::sleep, time::Duration};

use serde_json::json;

use super::{hide_until_others_close, select, site, step, wait_for_step};
use crate::{
    harness::profile::Profile,
    server::{Answer::*, Site},
};

const SLIDES: &str = "<title>Slides</title><script>
    onkeydown = (event) => { window.kept = event.key }</script>";

#[test]
fn only_a_page_that_cannot_be_closed_is_stopped_and_later() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--sleep-after", "12,1"]);
    browser.open(&site.url("/send")).click("#send");
    browser.loaded(&site.url("/answer"));
    let page = browser.open_tab(&site.url("/tall"));
    page.eval("scrollTo(0, 5000)");
    browser.open_tab(&site.url("/front"));
    wait_for_step(&browser, "Tall", "closed");
    // The answer was hidden before: it had its turn twice.
    sleep(Duration::from_secs(1));
    assert_eq!(browser.get(&step("Answer")), "light");
    wait_for_step(&browser, "Answer", "suspended");
    assert_eq!(site.count("/answer"), 1);

    select(&browser, "Tall");
    let page = browser.loaded(&site.url("/tall"));
    page.until("scrollY === 5000");
    assert_eq!(site.count("/tall"), 2);
    browser.close();
}

#[test]
fn a_page_that_was_in_use_is_looked_at_again_soon() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--sleep-after", "600,1"]);
    let page = browser.open(&site.url("/video"));
    page.until("!video.paused");
    browser.open_tab(&site.url("/front"));
    sleep(Duration::from_secs(3));
    assert_eq!(browser.get(&step("Video")), "awake");
    page.eval("video.srcObject = null");
    wait_for_step(&browser, "Video", "closed");
    browser.close();
}

#[test]
fn the_last_tab_that_was_left_waits_longer() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--sleep-after", "600,1,600"]);
    browser.open(&site.url("/tall"));
    browser.open_tab(&site.url("/next"));
    browser.open_tab(&site.url("/front"));
    wait_for_step(&browser, "Tall", "closed");
    sleep(Duration::from_secs(2));
    assert_eq!(browser.get(&step("Next")), "light");

    select(&browser, "Tall");
    wait_for_step(&browser, "Next", "closed");
    assert_eq!(browser.get(&step("Front")), "light");
    browser.close();
}

#[test]
fn a_page_left_at_the_very_key_keeps_it() {
    let pages = Site::start(&[
        ("/slides", Page(SLIDES)),
        ("/end", Page("<title>End</title>")),
    ]);
    let site = site();
    let profile = Profile::new("", json!({}));
    // The scripts stop as soon as the tab is left.
    let browser = profile.start_with(&["--sleep-after", "0,3"]);
    browser.open(&pages.url("/end"));
    let page = browser.open_tab(&pages.url("/slides"));
    let key = json!({ "type": "rawKeyDown", "key": "ArrowRight", "code": "ArrowRight" });
    page.call("Input.dispatchKeyEvent", key);
    select(&browser, "End");
    hide_until_others_close(&browser, &site);
    select(&browser, "Slides");
    let page = browser.page(&pages.url("/slides"));
    page.until("document.visibilityState === 'visible'");
    assert_eq!(page.eval("window.kept"), "ArrowRight");
    assert_eq!(pages.count("/slides"), 1);
    browser.close();
}
