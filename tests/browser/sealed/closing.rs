//! A page speaks as it closes: this is how many sites receive the forms that nobody sent.

use std::{thread, time::Duration};

use serde_json::{Value, json};

use super::{EMAIL, page, received, type_in};
use crate::{
    harness::{Browser, profile::Profile, wait_until},
    proxy::Proxy,
    server::{Answer::*, Site},
};

const FAREWELL: &str = "<input id=field type=email><script>
    onbeforeunload = (event) => event.preventDefault();
    const speak = (name) => {
      navigator.sendBeacon('/own', field.value);
      navigator.sendBeacon(`OTHER/${name}`, field.value);
      navigator.sendBeacon(`OTHER/ping-${name}`, 'closed');
    };
    for (const name of ['beforeunload', 'pagehide', 'unload']) addEventListener(name, () => speak(name));
    document.addEventListener('visibilitychange', () => { if (document.hidden) speak('hidden'); });
    </script>";

fn site(other: &Site) -> Site {
    Site::start(&[
        ("/", Page(page(other, FAREWELL))),
        ("/b", Page("<title>B</title>")),
    ])
}

fn fill(browser: &Browser, address: &str) {
    assert_eq!(browser.pages_of(address), 0, "two tabs have this address");
    type_in(&browser.open_tab(address), "#field", EMAIL);
    // The time to go back to the mouse.
    thread::sleep(Duration::from_millis(300));
}

fn agree_to_leave(browser: &Browser) {
    browser.until("S.question?.dialog === 'leave'");
    let leave = json!({ "accept": true, "text": "", "silence": false });
    browser.send("answer-dialog", leave);
}

/// The site itself still receives a draft, and the others what holds nothing of the user.
fn wait_for_farewell(site: &Site, other: &Site) {
    wait_until("the page speaks", || {
        site.count("/own") > 0 && other.count("/ping-pagehide") > 0
    });
}

#[test]
fn a_text_does_not_leave_with_its_tab() {
    let other = Site::start(&[]);
    let site = site(&other);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/b"));
    fill(&browser, &site.url("/"));
    browser.run("close-tab");
    agree_to_leave(&browser);
    browser.until("S.tabs.list.length === 1");
    wait_for_farewell(&site, &other);
    thread::sleep(Duration::from_millis(700));
    assert_eq!(received(&other), [""; 0]);
    browser.close();
}

#[test]
fn a_text_does_not_leave_when_the_tab_gets_another_view() {
    let other = Site::start(&[]);
    let site = site(&other);
    let (form, before) = (site.url("/"), site.url("/b"));
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--sleep-after", "1,2"]);
    browser.open(&before);
    browser.open(&form);
    let id = browser.get("S.tabs.active");
    browser.open_tab(&before);
    browser.until("S.tabs.list[0].sleep === 'closed'");
    browser.send("select-tab", json!({ "id": id }));
    type_in(&browser.loaded(&form), "#field", EMAIL);
    thread::sleep(Duration::from_millis(300));
    for site in [&site, &other] {
        site.forget();
    }
    browser.run("back");
    agree_to_leave(&browser);
    browser.loaded(&before);
    wait_for_farewell(&site, &other);
    thread::sleep(Duration::from_millis(700));
    assert_eq!(received(&other), [""; 0]);
    browser.close();
}

/// What a page tells to another site as it goes, long after the field was emptied.
const HOARDER: &str = "<input id=field type=email><script>
    let kept = '';
    field.addEventListener('input', () => { if (field.value.length > kept.length) kept = field.value; });
    EMPTYING
    addEventListener('pagehide', () => {
      navigator.sendBeacon('OTHER/kept', kept);
      navigator.sendBeacon('OTHER/ping-gone', 'closed');
    });
    </script>";

/// Opens a hoarder, and types an address there.
fn start_hoarder<'a>(profile: &'a Profile, other: &Site, emptying: &str) -> (Browser<'a>, Site) {
    let html = HOARDER.replace("EMPTYING", emptying);
    let site = Site::start(&[
        ("/", Page(page(other, &html))),
        ("/b", Page("<title>B</title>")),
        ("/c", Page("<title>C</title>")),
    ]);
    let browser = profile.start_with(&["--sleep-after", "1,3"]);
    type_in(&browser.open(&site.url("/")), "#field", EMAIL);
    (browser, site)
}

/// The user erased the text: nothing of theirs would be lost, and the tab can sleep.
#[test]
fn a_text_does_not_leave_with_the_view_of_a_tab_that_sleeps() {
    let other = Site::start(&[]);
    let profile = Profile::new("", json!({}));
    let (browser, site) = start_hoarder(&profile, &other, "");
    let form = browser.page(&site.url("/"));
    for _ in EMAIL.chars() {
        for kind in ["rawKeyDown", "keyUp"] {
            let key = json!({ "type": kind, "key": "Backspace", "code": "Backspace", "windowsVirtualKeyCode": 8 });
            form.call("Input.dispatchKeyEvent", key);
        }
    }
    form.until("field.value === '' && kept.includes('@')");
    let id = browser.get("S.tabs.active");
    browser.open_tab(&site.url("/b"));
    browser.until(&format!(
        "S.tabs.list.find((tab) => tab.id === {id}).sleep === 'closed'"
    ));
    wait_until("the page speaks", || other.count("/ping-gone") > 0);
    thread::sleep(Duration::from_millis(700));
    assert_eq!(received(&other), [""; 0]);
    browser.close();
}

/// The page emptied the field, not the user: what they wrote may only be in its scripts, and its view stays.
#[test]
fn a_page_that_empties_its_field_keeps_its_view_and_takes_nothing_away() {
    let emptying = "document.addEventListener('visibilitychange', () => { field.value = ''; });";
    let other = Site::start(&[]);
    let profile = Profile::new("", json!({}));
    let (browser, site) = start_hoarder(&profile, &other, emptying);
    let id = browser.get("S.tabs.active");
    browser.open_tab(&site.url("/b"));
    let witness = browser.get("S.tabs.active");
    browser.open_tab(&site.url("/c"));
    let sleep = |id: &Value| format!("S.tabs.list.find((tab) => tab.id === {id}).sleep");
    browser.until(&format!("{} === 'closed'", sleep(&witness)));
    thread::sleep(Duration::from_secs(1));
    assert_ne!(browser.get(&sleep(&id)), "closed");
    browser.send("close-tab", json!({ "id": id }));
    browser.until("S.tabs.list.length === 2");
    wait_until("the page speaks", || other.count("/ping-gone") > 0);
    thread::sleep(Duration::from_millis(700));
    assert_eq!(received(&other), [""; 0]);
    browser.close();
}

#[test]
fn a_text_does_not_leave_with_the_window() {
    let other = Site::start(&[]);
    let site = site(&other);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    fill(&browser, &site.url("/"));
    browser.close_with_a_text();
    assert_eq!(received(&other), [""; 0]);
    wait_for_farewell(&site, &other);
}

/// On a busy computer, a page speaks long after its window is closed: its requests must still be judged.
fn slow_site(other: &Site) -> Site {
    let slow = "<script>addEventListener('beforeunload', () => {
        const end = performance.now() + 700;
        while (performance.now() < end);
      });</script>";
    let html = format!("{slow}{FAREWELL}");
    let html = page(other, &html);
    Site::start(&[("/", Page(html)), ("/again", Page(html))])
}

#[test]
fn a_slow_page_takes_nothing_away_with_the_window() {
    let other = Site::start(&[]);
    let site = slow_site(&other);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    fill(&browser, &site.url("/"));
    browser.close_with_a_text();
    assert_eq!(received(&other), [""; 0]);
    wait_for_farewell(&site, &other);
}

/// The settings that need another engine close every page, then open it again.
#[test]
fn a_slow_page_takes_nothing_away_when_the_engine_starts_again() {
    let (other, behind) = (Site::start(&[]), Site::start(&[]));
    let site = slow_site(&other);
    let to = |site: &Site| site.address().port();
    let proxy = Proxy::start(&[
        ("127.0.0.1", to(&site), site.address()),
        ("localhost", to(&other), behind.address()),
    ]);
    let mut settings = proxy.settings();
    settings["mullvad"] = json!(false);
    let profile = Profile::new("", settings);
    let mut browser = profile.start();
    // The engine opens the first page again, behind the second one.
    for (path, change) in [
        ("/", json!({ "language": "french" })),
        ("/again", json!({ "mullvad": true })),
    ] {
        fill(&browser, &site.url(path));
        for site in [&site, &other, &behind] {
            site.forget();
        }
        browser.post("set", json!({ "change": change }));
        browser.wait_for_new_engine();
        browser.loaded(&site.url(path));
        assert_eq!(received(&other), [""; 0], "{change}");
        assert_eq!(received(&behind), [""; 0], "{change}");
        wait_for_farewell(&site, &other);
    }
    browser.close();
}
