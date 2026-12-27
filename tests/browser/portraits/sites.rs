//! Brume with real sites, for its installer, its settings and GitHub. Nobody is signed in: these pages are public.

use std::{env, fs, path::Path, thread, time::Duration};

use serde_json::{Value, json};

use crate::harness::{Browser, profile::Profile};

/// The sites that stay at the top, then two groups. The first page of the first group is the one of the pictures.
struct Places {
    language: &'static str,
    pinned: [&'static str; 3],
    groups: [(&'static str, &'static [&'static str]); 2],
}

const BRUME: [&str; 2] = [
    "https://github.com/LinuxAPerte/brume",
    "https://github.com/LinuxAPerte/brume/releases",
];
const PLACES: [Places; 2] = [
    Places {
        language: "french",
        pinned: [
            "https://fr.wikipedia.org/",
            "https://github.com/LinuxAPerte",
            "https://commons.wikimedia.org/wiki/Accueil",
        ],
        groups: [
            (
                "Week-end",
                &[
                    "https://www.openstreetmap.org/#map=12/47.3500/-3.1700",
                    "https://fr.wikipedia.org/wiki/Belle-%C3%8Ele-en-Mer",
                    "https://fr.wikipedia.org/wiki/Quiberon",
                ],
            ),
            ("Brume", &BRUME),
        ],
    },
    Places {
        language: "english",
        pinned: [
            "https://en.wikipedia.org/",
            "https://github.com/LinuxAPerte",
            "https://commons.wikimedia.org/wiki/Main_Page",
        ],
        groups: [
            (
                "Weekend",
                &[
                    "https://en.wikipedia.org/wiki/Belle_%C3%8Ele",
                    "https://en.wikipedia.org/wiki/Quiberon",
                    "https://en.wikipedia.org/wiki/Brittany",
                ],
            ),
            ("Brume", &BRUME),
        ],
    },
];

/// Opens a page in a new tab, whose number is given.
fn open(browser: &Browser, address: &str) -> Value {
    let before = browser.get("S.tabs.active");
    browser.send("navigate", json!({ "input": address, "newTab": true }));
    browser.until(&format!(
        "S.tabs.active !== {before} && S.page?.painted && !S.page.loading && S.tabs.list.find((tab) => tab.id === S.tabs.active).icon"
    ));
    browser.get("S.tabs.active")
}

fn save(browser: &Browser, name: &str) {
    let folder = env::var_os("BRUME_PICTURES").expect("the folder of the pictures");
    // The end of what moves in the interface.
    thread::sleep(Duration::from_millis(1500));
    let path = Path::new(&folder).join(format!("{name}.bmp"));
    fs::write(path, browser.picture()).unwrap();
}

fn take(places: &Places) {
    let language = places.language;
    let window = json!({ "x": 0, "y": 0, "width": 1600, "height": 1000, "maximized": false });
    let profile = Profile::new("", json!({ "language": language, "window": window }));
    let browser = profile.start_with(&["--scale", "1.4"]);
    for address in places.pinned {
        let tab = open(&browser, address);
        browser.send("group", json!({ "action": "pin", "tab": tab }));
    }
    let mut shown = json!(null);
    for (name, addresses) in places.groups {
        for (index, address) in addresses.iter().enumerate() {
            let tab = open(&browser, address);
            if index == 0 {
                let new = json!({ "action": "new", "tab": tab, "name": name });
                browser.send("group", new);
                browser.until(&format!(
                    "S.tabs.groups.some((group) => group.name === '{name}')"
                ));
            } else {
                let group = browser.get(&format!(
                    "S.tabs.groups.find((group) => group.name === '{name}').id"
                ));
                let command = json!({ "action": "move", "tab": tab, "group": group });
                browser.send("group", command);
            }
            if shown.is_null() {
                shown = tab;
            }
            if address.contains("openstreetmap") {
                // The words of welcome take half of the map.
                let map = browser.get("S.page.url");
                let map = browser.loaded(map.as_str().unwrap());
                map.until("document.querySelector('.welcome .btn-close')");
                map.click(".welcome .btn-close");
            }
        }
    }
    let blank = browser.get("S.tabs.list.find((tab) => tab.kind === 'new-tab').id");
    for style in ["simple", "cells"] {
        browser.set("style", json!(style));
        for theme in ["light", "dark"] {
            browser.set("theme", json!(theme));
            // The icon of GitHub is black or white from the start.
            let list = browser.get("S.tabs.list.filter((tab) => tab.url.includes('//github.com')).map((tab) => tab.id)");
            for tab in list.as_array().unwrap() {
                browser.send("select-tab", json!({ "id": tab }));
                browser.until(&format!("S.tabs.active === {tab}"));
                browser.run("reload");
                browser.until("S.page.loading");
                browser.until("!S.page.loading && S.page.painted");
                thread::sleep(Duration::from_millis(700));
            }
            browser.send("select-tab", json!({ "id": shown }));
            browser.until(&format!("S.tabs.active === {shown}"));
            save(&browser, &format!("{language}-{style}-site-{theme}"));
            browser.send("select-tab", json!({ "id": blank }));
            browser.until("S.page.kind === 'new-tab'");
            save(&browser, &format!("{language}-{style}-{theme}"));
            browser.set("sidebarCollapsed", json!(true));
            save(&browser, &format!("{language}-{style}-narrow-{theme}"));
            browser.set("tabLayout", json!("horizontal"));
            save(&browser, &format!("{language}-{style}-top-{theme}"));
            browser.set("tabLayout", json!("vertical"));
            browser.set("sidebarCollapsed", json!(false));
        }
    }
    // Nothing is left to prove, and the window may ask to stay or not.
    browser.kill();
}

/// The maps refuse those who ask for too much: only this one shows them, and some minutes must pass before the next time.
#[test]
#[ignore = "needs the Internet, and only makes pictures"]
fn the_real_sites_in_french() {
    take(&PLACES[0]);
}

#[test]
#[ignore = "needs the Internet, and only makes pictures"]
fn the_real_sites_in_english() {
    take(&PLACES[1]);
}
