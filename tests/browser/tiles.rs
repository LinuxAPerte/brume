//! The view of every tab with the pages of real sites: long titles, one site for all, tabs that slept.

use serde_json::json;

use crate::{
    harness::{Browser, devtools::Page, profile::Profile},
    server::{Answer, Site},
};

const PAGE: Answer = Answer::Page("<title>Lamp</title><p>lamp</p>");
const LONG: Answer = Answer::Page(
    "<title>The very long story of a lamp that nobody could light, told by those who tried, volume one, with its notes,
     its drawings and everything that was found later in the attic of the old house by the sea</title><p>long</p>",
);

fn settings() -> serde_json::Value {
    json!({ "style": "simple", "language": "english" })
}

fn open_behind(browser: &Browser, address: &str) {
    let input = json!({ "input": address, "newTab": true, "background": true });
    browser.send("navigate", input);
}

fn show_every_tab(interface: &Page, count: usize) {
    interface.eval("document.getElementById('overview-button').click()");
    interface.until(&format!(
        "document.querySelectorAll('.tile img').length === {count}
         && [...document.querySelectorAll('.tile img')].every((image) => image.naturalWidth)"
    ));
}

#[test]
fn a_long_title_leaves_its_tile_as_wide_as_the_others() {
    let site = Site::start(&[("/a", PAGE), ("/long", LONG), ("/b", PAGE)]);
    let profile = Profile::new("", settings());
    let browser = profile.start();
    browser.open(&site.url("/a"));
    for address in ["/long", "/b"] {
        open_behind(&browser, &site.url(address));
    }
    browser.until("S.tabs.list.every((tab) => !tab.loading && tab.title)");
    let interface = browser.interface();
    show_every_tab(&interface, 3);
    let widths =
        "[...document.querySelectorAll('.tile-page')].map((tile) => Math.round(tile.offsetWidth))";
    let widths = interface.eval(widths);
    assert_eq!(widths[1], widths[0]);
    assert_eq!(widths[2], widths[0]);
    browser.close();
}

#[test]
fn a_tab_that_woke_up_never_shows_a_broken_picture() {
    let site = Site::start(&[("/a", PAGE), ("/b", PAGE)]);
    let profile = Profile::new("", settings());
    let browser = profile.start_with(&["--sleep-after", "1,600"]);
    browser.open(&site.url("/a"));
    let first = browser.get("S.tabs.active");
    browser.open_tab(&site.url("/b"));
    browser.until("S.tabs.list[0].sleep === 'light'");
    let interface = browser.interface();
    show_every_tab(&interface, 2);
    interface.eval("document.getElementById('overview-button').click()");
    browser.send("select-tab", json!({ "id": first }));
    browser.until("S.tabs.list[0].sleep !== 'light'");
    // The interface keeps what it has already shown: this address is new to it.
    let broken = "Promise.all(S.tabs.list.filter((tab) => tab.picture).map(async (tab) => {
        const image = Object.assign(new Image(), { src: `pictures/${tab.id}/${tab.picture}/again` });
        return image.decode().then(() => null, () => tab.title);
    })).then((names) => names.filter(Boolean))";
    assert_eq!(browser.get(broken), json!([]));
    browser.close();
}

#[test]
fn a_proposal_counts_one_group_and_stays_in_its_box() {
    let site = Site::start(&[("/a", PAGE)]);
    let profile = Profile::new("", settings());
    let browser = profile.start();
    browser.open(&site.url("/a"));
    for index in 1..22 {
        open_behind(&browser, &site.url(&format!("/a?{index}")));
    }
    let interface = browser.interface();
    interface.until("document.querySelector('.possible p')?.innerText.replaceAll('\\u00a0', ' ') === '22 tabs can go in a group'");
    let places = "(() => {
        const [box, text, close] = ['', ' p', ' .icon-button']
            .map((part) => document.querySelector(`.possible${part}`).getBoundingClientRect());
        return [box.height > text.height + 20, close.left >= text.right, close.top < text.bottom];
    })()";
    assert_eq!(interface.eval(places), json!([true, true, true]));
    browser.close();
}
