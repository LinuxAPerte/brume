//! The tabs of the last time, open again at each start for who asks for it. Their addresses stay on the disk.

use std::{fs, path::PathBuf, time::Duration};

use serde_json::{Value, json};

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{Answer::Page, Site},
};

const PATHS: &str = "S.tabs.list.map((tab) => tab.url.split('/').at(-1)).join(' ')";

fn site() -> Site {
    Site::start(
        &["/one", "/two", "/three", "/four"].map(|path| (path, Page("<title>Lamp</title>lamp"))),
    )
}

fn file(profile: &Profile) -> PathBuf {
    profile.data().join("session.bin")
}

fn select(browser: &Browser, path: &str) {
    let tab = browser.get(&format!(
        "S.tabs.list.find((tab) => tab.url.endsWith('{path}')).id"
    ));
    browser.send("select-tab", json!({ "id": tab }));
    browser.until(&format!("S.page?.url?.endsWith('{path}')"));
}

fn asleep(browser: &Browser) -> Value {
    browser.get("S.tabs.list.filter((tab) => tab.sleep !== 'awake').length")
}

#[test]
fn the_tabs_come_back_at_their_place_and_only_while_it_is_asked() {
    let site = site();
    let profile = Profile::new("", json!({ "reopenTabs": true }));
    let browser = profile.start();
    browser.open(&site.url("/one"));
    browser.open_tab(&site.url("/two"));
    browser.open_tab(&site.url("/three"));
    select(&browser, "/two");
    browser.close();
    let written = fs::read(file(&profile)).unwrap();
    for clear in ["127.0.0.1", "http", "three"] {
        let found = written
            .windows(clear.len())
            .any(|part| part == clear.as_bytes());
        assert!(!found, "{clear} is readable in the file");
    }

    let browser = profile.start();
    browser.until(&format!(
        "{PATHS} === 'one two three' && S.page?.url?.endsWith('/two') && S.page.painted"
    ));
    // The others wait until somebody goes there, and nothing is asked.
    assert_eq!(asleep(&browser), 2);
    assert_eq!(browser.get("S.offer"), json!(null));
    browser.set("reopenTabs", json!(false));
    browser.until("S.settings.reopenTabs === false");
    browser.close();
    assert!(!file(&profile).exists());
    let browser = profile.start();
    browser.until("S.vault && S.page?.kind === 'new-tab'");
    assert_eq!(browser.get("S.tabs.list.length"), 1);
    browser.close();
}

#[test]
fn a_hidden_page_never_comes_back() {
    let site = site();
    let settings =
        json!({ "reopenTabs": true, "offerReopen": false, "veiledSites": ["localhost"] });
    let profile = Profile::new("", settings);
    let browser = profile.start();
    browser.open(&site.url("/one"));
    browser.open_tab(&site.url_of("localhost", "/two"));
    browser.close();
    let browser = profile.start();
    browser.until(&format!("{PATHS} === 'one' && S.page?.painted"));
    browser.close();
}

#[test]
fn the_groups_come_back_as_groups() {
    let site = site();
    let profile = Profile::new("", json!({ "reopenTabs": true, "keepGroups": true }));
    let browser = profile.start();
    browser.open(&site.url("/one"));
    browser.open_tab(&site.url("/two"));
    let tab = browser.get("S.tabs.active");
    browser.send(
        "group",
        json!({ "action": "new", "tab": tab, "name": "Phare" }),
    );
    browser.until("S.tabs.groups.length === 1");
    select(&browser, "/one");
    browser.close();
    for _ in 0..2 {
        let browser = profile.start();
        browser.until(&format!(
            "{PATHS} === 'two one' && S.page?.url?.endsWith('/one')"
        ));
        assert_eq!(
            browser.get("S.tabs.groups.map((group) => group.name)"),
            json!(["Phare"])
        );
        assert_eq!(browser.get("S.tabs.kept"), json!([]));
        browser.close();
    }
}

#[test]
fn after_a_sudden_stop_the_user_chooses() {
    let site = site();
    let profile = Profile::new("", json!({ "reopenTabs": true }));
    let browser = profile.start();
    browser.open(&site.url("/one"));
    browser.close();
    // It opens by itself after a normal end, and one of its pages may then stop Brume.
    let browser = profile.start();
    browser.until("S.page?.url?.endsWith('/one') && S.page.painted");
    std::thread::sleep(Duration::from_millis(500));
    browser.kill();
    let browser = profile.start();
    browser.until("S.offer?.kind === 'reopen' && S.offer.count === 1");
    assert_eq!(browser.get("S.page.kind"), "new-tab");
    let interface = browser.interface();
    interface.until("document.querySelector('.is-offer')");
    interface.allow(".is-offer .is-primary");
    browser.until("S.page?.url?.endsWith('/one')");
    browser.close();
}

#[test]
fn a_link_of_another_program_stays_in_front() {
    let site = site();
    let profile = Profile::new("", json!({ "reopenTabs": true }));
    let browser = profile.start();
    browser.open(&site.url("/one"));
    browser.close();
    wait_until("the tabs are written", || file(&profile).exists());
    let browser = profile.start_at(&site.url("/four"));
    browser.until(&format!(
        "{PATHS} === 'four one' && S.page?.url?.endsWith('/four')"
    ));
    assert_eq!(asleep(&browser), 1);
    browser.close();
}
