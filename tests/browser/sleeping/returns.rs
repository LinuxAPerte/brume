//! A page whose view is closed, opened again and closed again is still the one that the user left.

use std::{thread, time::Duration};

use serde_json::json;

use super::{DELAYS, select, wait_for_step};
use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{Answer::*, Site},
};

/// A hidden page is not drawn: this one is short until somebody sees it.
const LATE: &str = "<title>Late</title><script>
    requestAnimationFrame(() => { document.body.style.height = '9000px' });
    window.basket = sessionStorage.getItem('basket')</script>";
/// Its messages are read as soon as it is on the screen.
const MESSAGES: &str = "<title>Messages</title><script>
    window.isShown = !document.hidden;
    window.turns = 0;
    setInterval(() => { window.turns += 1 }, 50);
    document.onvisibilitychange = () => {
      window.isShown = !document.hidden;
      if (window.isShown) navigator.sendBeacon('/read');
    }</script>";
const FRONT: &str = "<title>Front</title>";

fn rest_on_first_tab(browser: &Browser) {
    let script =
        "document.querySelector('[data-tab]').dispatchEvent(new PointerEvent('pointerenter'))";
    browser.interface().eval(script);
}

/// Opens `/late` after another page, moves in it, and leaves it until its view is closed.
fn leave_late_page(browser: &Browser, site: &Site) {
    browser.open(&site.url("/before"));
    let page = browser.open(&site.url("/late"));
    page.until("document.body.scrollHeight === 9000");
    // The page only knows that it moved once it is drawn there.
    page.eval("new Promise((done) => { onscroll = () => done(0); scrollTo(0, 5000) })");
    page.eval("sessionStorage.setItem('basket', 'lamp')");
    browser.open_tab(&site.url("/front"));
    wait_for_step(browser, "Late", "closed");
}

fn assert_late_page_is_back(browser: &Browser, site: &Site) {
    let page = browser.loaded(&site.url("/late"));
    page.until("scrollY === 5000");
    assert_eq!(page.eval("window.basket"), "lamp");
    browser.until("S.page.canGoBack");
    browser.run("back");
    browser.loaded(&site.url("/before"));
}

const LATE_SITE: [(&str, crate::server::Answer); 3] = [
    ("/before", Page("<title>Before</title>")),
    ("/late", Page(LATE)),
    ("/front", Page(FRONT)),
];

#[test]
fn a_page_opened_for_nothing_keeps_the_place_of_the_user() {
    let site = Site::start(&LATE_SITE);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&DELAYS);
    leave_late_page(&browser, &site);
    for count in [2, 3] {
        rest_on_first_tab(&browser);
        wait_until("the page is asked again", || site.count("/late") == count);
        wait_for_step(&browser, "Late", "closed");
    }
    rest_on_first_tab(&browser);
    wait_until("the page is asked again", || site.count("/late") == 4);
    browser.until("!S.tabs.list[0].loading");
    thread::sleep(Duration::from_millis(500));
    select(&browser, "Late");
    assert_late_page_is_back(&browser, &site);
    browser.close();
}

#[test]
fn a_closed_page_outlives_its_site_and_the_engine() {
    let site = Site::start(&LATE_SITE);
    let port = site.address().port();
    let profile = Profile::new("", json!({}));
    let mut browser = profile.start_with(&DELAYS);
    leave_late_page(&browser, &site);
    browser.crash_engine();
    browser.wait_for_new_engine();
    browser.loaded(&site.url("/front"));
    drop(site);
    rest_on_first_tab(&browser);
    thread::sleep(Duration::from_secs(5));
    let id = browser.get("S.tabs.list[0].id");
    browser.send("select-tab", json!({ "id": id }));
    assert_eq!(browser.problem()["kind"], "load");
    let site = Site::start_at(port, &LATE_SITE);
    browser.run("reload");
    assert_late_page_is_back(&browser, &site);
    browser.close();
}

#[test]
fn a_page_does_not_know_that_its_picture_is_taken() {
    let site = Site::start(&[
        ("/messages", Page(MESSAGES)),
        ("/front", Page(FRONT)),
        ("/read", Page("")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&DELAYS);
    browser
        .open(&site.url("/messages"))
        .until("window.isShown && window.turns > 5");
    let read = site.count("/read");
    browser.open_tab(&site.url("/front"));
    wait_for_step(&browser, "Messages", "closed");
    thread::sleep(Duration::from_millis(500));
    assert_eq!(site.count("/read"), read);

    // Whenever the user comes back, the page knows it and goes on.
    for delay in [2900, 3000, 3100, 3200, 3300] {
        select(&browser, "Messages");
        let page = browser.loaded(&site.url("/messages"));
        page.until("window.isShown");
        let turns = page.eval("window.turns");
        page.until(&format!("window.turns > {turns}"));
        select(&browser, "Front");
        thread::sleep(Duration::from_millis(delay));
    }
    browser.close();
}
