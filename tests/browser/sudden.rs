//! What comes back after Brume, or its computer, stopped suddenly. After a normal end, nothing does.

use std::{fs, path::PathBuf, time::Duration};

use serde_json::json;

use crate::{
    harness::{
        Browser,
        profile::{Profile, holders_of},
        wait_until,
    },
    server::{Answer::Page, Site},
};

const COUNT: &str = "S.offer?.kind === 'reopen' && S.offer.count";

fn site() -> Site {
    Site::start(&[
        (
            "/one",
            Page("<title>One</title>one<script>localStorage.setItem('k', 'suddenmark')</script>"),
        ),
        ("/two", Page("<title>Two</title>two")),
        ("/three", Page("<title>Three</title>three")),
    ])
}

fn file(profile: &Profile) -> PathBuf {
    profile.data().join("session.bin")
}

/// Opens the three pages and waits until they are in the file.
fn open_all(browser: &Browser, profile: &Profile, site: &Site) {
    browser.open(&site.url("/one"));
    browser.open_tab(&site.url("/two"));
    let before = fs::read(file(profile)).ok();
    browser.open_tab(&site.url("/three"));
    wait_until("the addresses are written", || {
        let now = fs::read(file(profile)).ok();
        now.is_some() && now != before
    });
    // The writing of the last page can be the next one.
    std::thread::sleep(Duration::from_millis(2500));
}

fn answer(browser: &Browser, accepts: bool) {
    let interface = browser.interface();
    interface.until("document.querySelector('.is-offer')");
    if accepts {
        interface.allow(".is-offer .is-primary");
    } else {
        interface.click(".is-offer .button:not(.is-primary)");
    }
    browser.until("S.offer === null");
}

fn paths(browser: &Browser) -> serde_json::Value {
    browser.get("S.tabs.list.map((tab) => [tab.url.split('/').at(-1), tab.sleep])")
}

#[test]
fn the_tabs_are_offered_after_one_sudden_stop_and_after_two() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    open_all(&browser, &profile, &site);
    browser.kill();
    assert!(!holders_of(&profile.data(), "suddenmark").is_empty());
    let written = fs::read(file(&profile)).unwrap();
    for clear in ["127.0.0.1", "http", "/one"] {
        let found = written
            .windows(clear.len())
            .any(|part| part == clear.as_bytes());
        assert!(!found, "{clear} is readable in the file");
    }

    // Nobody answers, and Brume stops again: the data of the sites are gone, not the offer.
    let browser = profile.start();
    browser.until(&format!("{COUNT} === 3"));
    assert_eq!(browser.get("S.tabs.list.length"), 1);
    browser.kill();
    assert_eq!(holders_of(&profile.data(), "suddenmark"), [""; 0]);

    let browser = profile.start();
    browser.until(&format!("{COUNT} === 3"));
    answer(&browser, true);
    browser.until("S.page?.url?.endsWith('/one') && S.page.painted");
    assert_eq!(
        paths(&browser),
        json!([["one", "awake"], ["two", "closed"], ["three", "closed"]])
    );
    browser.close();
    assert!(!file(&profile).exists());

    let browser = profile.start();
    browser.until("S.tabs.kept && S.vault && !S.vault.hasFailed");
    assert_eq!(browser.get("S.offer"), json!(null));
    assert_eq!(browser.get("S.tabs.list.length"), 1);
    browser.close();
}

#[test]
fn a_refusal_and_a_normal_end_erase_the_addresses() {
    let site = site();
    let profile = Profile::new("", json!({}));
    for refuses in [true, false] {
        let browser = profile.start();
        open_all(&browser, &profile, &site);
        browser.kill();
        let browser = profile.start();
        browser.until(&format!("{COUNT} === 3"));
        if refuses {
            answer(&browser, false);
            wait_until("the file goes away", || !file(&profile).exists());
            assert_eq!(browser.get("S.tabs.list.length"), 1);
        }
        browser.close();
        assert!(!file(&profile).exists());
    }
}

#[test]
fn no_hidden_page_is_written_nor_any_page_once_the_user_refuses_it() {
    let site = site();
    let profile = Profile::new("", json!({ "veiledSites": ["127.0.0.1"] }));
    let browser = profile.start();
    let hidden = site.url("/one");
    browser.open(&hidden);
    browser.open_tab(&site.url_of("localhost", "/two"));
    wait_until("the other page is written", || file(&profile).exists());
    std::thread::sleep(Duration::from_millis(2500));
    browser.kill();
    let browser = profile.start();
    browser.until(&format!("{COUNT} === 1"));
    browser.set("offerReopen", json!(false));
    browser.until("S.offer === null");
    wait_until("the file goes away", || !file(&profile).exists());
    browser.open(&site.url_of("localhost", "/three"));
    std::thread::sleep(Duration::from_millis(2500));
    assert!(!file(&profile).exists());
    browser.kill();
    let browser = profile.start();
    browser.until("S.vault && S.settings.offerReopen === false");
    assert_eq!(browser.get("S.offer"), json!(null));
    browser.close();
}

#[test]
fn a_corrected_engine_starts_when_the_user_wants_and_the_tabs_come_back() {
    let site = site();
    let profile = Profile::new("", json!({ "veiledSites": ["127.0.0.1"] }));
    let mut browser = profile.start_with(&["--native"]);
    browser.open(&site.url_of("localhost", "/one"));
    browser.open_tab(&site.url("/two"));
    browser.open_tab(&site.url_of("localhost", "/three"));
    browser.tell("newer-engine");
    browser.until("S.offer?.kind === 'engine'");
    // Nothing starts again by itself.
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(browser.get("S.tabs.list.length"), 3);
    browser.send(
        "answer-offer",
        json!({ "offer": "engine", "accepts": true }),
    );
    browser.wait_for_new_engine();
    browser.until("S.offer === null && S.page?.url?.endsWith('/three') && S.page.painted");
    let urls = browser.get("S.tabs.list.map((tab) => tab.url.split('/').at(-1))");
    assert_eq!(urls, json!(["one", "three"]));
    browser.close();
}
