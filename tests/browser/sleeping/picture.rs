//! The picture of a page whose view was closed, shown until the page is drawn again.

use serde_json::json;

use super::{DELAYS, select, wait_for_step};
use crate::{
    harness::{
        profile::{Profile, holders_of},
        wait_until,
    },
    server::{Answer::*, Site},
};

const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];

/// Green the first time, blue the next ones, and only far from its top.
const PLACE: &str = "<!doctype html><title>Place</title><body style='margin: 0; background: red'>
    <div id=place style='margin-top: 5000px; height: 4000px; background: lime'></div>
    <script>
      if (sessionStorage.getItem('seen')) place.style.background = 'blue';
      sessionStorage.setItem('seen', 'yes');
    </script>";

/// The engine changes the colours a little to keep a picture.
fn is_like(color: [u8; 3], expected: [u8; 3]) -> bool {
    color
        .iter()
        .zip(expected)
        .all(|(&one, other)| one.abs_diff(other) < 12)
}

#[test]
fn the_picture_is_shown_until_the_page_is_drawn() {
    let site = Site::start(&[
        ("/place", HeldPage(PLACE)),
        ("/front", Page("<title>Front</title>")),
    ]);
    site.mend(true);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&DELAYS);
    let page = browser.open(&site.url("/place"));
    page.eval("scrollTo(0, 5000)");
    wait_until("the page is drawn", || browser.color(0.6, 0.6) == GREEN);
    browser.open_tab(&site.url("/front"));
    wait_for_step(&browser, "Place", "closed");
    assert!(browser.get("S.page.picture").is_null());

    site.mend(false);
    select(&browser, "Place");
    wait_until("the picture is shown", || {
        is_like(browser.color(0.6, 0.6), GREEN)
    });
    browser.until("S.page.loading && !S.page.painted");
    site.mend(true);
    wait_until("the page is back", || {
        let color = browser.color(0.6, 0.6);
        assert!(is_like(color, GREEN) || color == BLUE, "{color:?}");
        color == BLUE
    });
    browser.until("S.page.painted && S.page.picture === null");
    let page = browser.loaded(&site.url("/place"));
    assert_eq!(page.eval("scrollY"), 5000);
    browser.close();
}

#[test]
fn a_closed_page_comes_back_when_the_mouse_rests_on_its_tab() {
    let site = Site::start(&[
        ("/place", Page(PLACE)),
        ("/front", Page("<title>Front</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&DELAYS);
    let address = site.url("/place");
    browser.open(&address).eval("scrollTo(0, 5000)");
    browser.open_tab(&site.url("/front"));
    wait_for_step(&browser, "Place", "closed");

    let first = "document.querySelector('[data-tab]')";
    let interface = browser.interface();
    interface.eval(&format!(
        "{first}.dispatchEvent(new PointerEvent('pointerenter'))"
    ));
    wait_until("the page is asked again", || site.count("/place") == 2);
    // Nobody presses: it is closed again.
    wait_for_step(&browser, "Place", "closed");
    interface.eval(&format!(
        "{first}.dispatchEvent(new PointerEvent('pointerenter'))"
    ));
    wait_until("the page is asked again", || site.count("/place") == 3);
    select(&browser, "Place");
    wait_until("the page is back", || browser.color(0.6, 0.6) == BLUE);
    assert_eq!(browser.page(&address).eval("scrollY"), 5000);
    assert_eq!(site.count("/place"), 3);
    browser.close();
}

#[test]
fn without_the_site_the_last_picture_stays() {
    let answers = [
        ("/place", Page(PLACE)),
        ("/front", Page("<title>Front</title>")),
    ];
    let site = Site::start(&answers);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&DELAYS);
    let address = site.url("/place");
    browser.open(&address).eval("scrollTo(0, 5000)");
    browser.open_tab(&site.url("/front"));
    wait_for_step(&browser, "Place", "closed");

    let port = site.address().port();
    drop(site);
    select(&browser, "Place");
    assert_eq!(browser.problem()["kind"], "load");
    wait_until("the picture is shown", || {
        is_like(browser.color(0.6, 0.6), GREEN)
    });
    browser.until("document.querySelector('.last-picture-bar').textContent.includes('127.0.0.1')");

    browser.run("reload");
    browser.until("S.page.loading");
    browser.until("!S.page.loading && S.page.problem?.kind === 'load' && S.page.picture !== null");

    // The network is back: nothing has to be asked by hand.
    let _site = Site::start_at(port, &answers);
    let interface = browser.interface();
    interface.eval("dispatchEvent(new Event('online'))");
    wait_until("the page is back", || browser.color(0.6, 0.6) == BLUE);
    assert_eq!(browser.loaded(&address).eval("scrollY"), 5000);
    // Another address does not take the picture of this one.
    assert!(browser.get("S.page.picture").is_null());
    browser.close();
}

#[test]
fn a_picture_is_neither_shared_nor_written() {
    let site = Site::start(&[
        ("/place", HeldPage(PLACE)),
        ("/front", Page("<title>Front</title>")),
    ]);
    site.mend(true);
    let profile = Profile::new("", json!({ "veiledSites": ["127.0.0.1"] }));
    let browser = profile.start_with(&DELAYS);
    browser.open(&site.url("/place")).eval("scrollTo(0, 5000)");
    browser.open_tab(&site.url("/front").replace("127.0.0.1", "localhost"));
    // Its title is hidden too.
    browser.until("S.tabs.list[0].sleep === 'closed'");
    wait_until("the veil is lifted", || browser.is_captured());

    site.mend(false);
    let id = browser.get("S.tabs.list[0].id");
    browser.send("select-tab", json!({ "id": id }));
    browser.until("document.querySelector('.page-picture')?.naturalWidth > 0");
    assert!(!browser.is_captured());
    assert!(!is_like(browser.color(0.6, 0.6), GREEN));
    site.mend(true);
    browser.loaded(&site.url("/place"));
    browser.close();
    // Every picture made by the engine holds this word.
    assert_eq!(holders_of(&profile.data(), "JFIF"), [""; 0]);
}

#[test]
fn a_picture_leaves_with_its_tab() {
    let site = Site::start(&[
        ("/place", HeldPage(PLACE)),
        ("/front", Page("<title>Front</title>")),
    ]);
    site.mend(true);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&DELAYS);
    browser.open(&site.url("/place"));
    browser.open_tab(&site.url("/front"));
    wait_for_step(&browser, "Place", "closed");
    site.mend(false);
    select(&browser, "Place");
    browser.until("document.querySelector('.page-picture')?.naturalWidth > 0");

    let address = "document.querySelector('.page-picture').src";
    let address = browser.interface().eval(address);
    let address = address.as_str().unwrap();
    let is_served = |other: &str| {
        // Another end, which the interface has not kept.
        browser.interface().eval(&format!(
            "new Promise((done) => {{
               const picture = new Image();
               picture.onload = () => done(true);
               picture.onerror = () => done(false);
               picture.src = '{address}{other}';
             }})"
        ))
    };
    assert_eq!(is_served("1"), true);
    browser.run("close-tab");
    browser.until("S.page.title === 'Front'");
    assert_eq!(is_served("2"), false);
    browser.close();
}
