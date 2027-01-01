//! What stays on the disk after the browser.

use std::fs;

use serde_json::{Value, json};

use crate::{
    harness::{
        Browser,
        profile::{Profile, holders_of},
    },
    server::{Answer::*, Site},
};

/// Everything a page can store. The values of the cookies are encrypted on the disk, so the name of
/// the cookie is the one to look for.
const STORES: &str = "<title>S</title><script>
    const open = (name) => new Promise((done, failed) => {
      const request = indexedDB.open(name);
      request.onupgradeneeded = () => request.result.createObjectStore('values');
      request.onsuccess = () => done(request.result);
      request.onerror = failed;
    });
    async function store(name) {
      document.cookie = `${name}-cookie=1; max-age=99999`;
      localStorage.setItem('key', `${name}-local`);
      const base = await open('base');
      await new Promise((done) => {
        const change = base.transaction('values', 'readwrite');
        change.objectStore('values').put(`${name}-database`, 'key');
        change.oncomplete = done;
      });
      base.close();
      const cache = await caches.open('cache');
      await cache.put('/kept-by-script', new Response(`${name}-script-cache`));
      await fetch(`/${name}`).then((answer) => answer.text());
    }
    async function read() {
      const base = await open('base');
      const value = await new Promise((done) => {
        const request = base.transaction('values').objectStore('values').get('key');
        request.onsuccess = () => done(request.result ?? null);
      });
      base.close();
      return [document.cookie, localStorage.getItem('key'), value, await caches.has('cache')];
    }
    </script>";

/// The names of the sites are searched too.
pub const KEPT: &str = "keptmark.localhost";
pub const ERASED: &str = "erasedmark.localhost";

const KEPT_KINDS: &[&str] = &["cookie", "local", "database"];
const ALL_KINDS: &[&str] = &[
    "cookie",
    "local",
    "database",
    "script-cache",
    "engine-cache",
];

pub fn site() -> Site {
    Site::start(&[
        ("/s", Page(STORES)),
        ("/keptmark", Cached("keptmark-engine-cache")),
        ("/erasedmark", Cached("erasedmark-engine-cache")),
    ])
}

pub fn store(browser: &Browser, address: &str, name: &str) {
    let page = browser.open(address);
    page.eval(&format!("store('{name}')"));
    assert_eq!(read(browser, address), all(name));
}

pub fn read(browser: &Browser, address: &str) -> Value {
    browser.open(address).eval("read()")
}

fn all(name: &str) -> Value {
    json!([
        format!("{name}-cookie=1"),
        format!("{name}-local"),
        format!("{name}-database"),
        true
    ])
}

/// Kinds of data of this name that can be found in the data folder.
fn kinds_on_disk<'a>(profile: &Profile, name: &str, kinds: &[&'a str]) -> Vec<&'a str> {
    let mut found = kinds.to_vec();
    found.retain(|kind| !holders_of(&profile.data(), &format!("{name}-{kind}")).is_empty());
    found
}

#[test]
fn only_the_data_of_kept_sites_stays() {
    let site = site();
    let (kept, erased) = (site.url_of(KEPT, "/s"), site.url_of(ERASED, "/s"));
    let nothing = json!(["", null, null, false]);
    let profile = Profile::new("", json!({ "keptSites": [KEPT] }));
    let browser = profile.start();
    store(&browser, &kept, "keptmark");
    store(&browser, &erased, "erasedmark");
    browser.close();
    assert_eq!(kinds_on_disk(&profile, "keptmark", ALL_KINDS), KEPT_KINDS);
    assert_eq!(holders_of(&profile.data(), "erasedmark"), [""; 0]);

    let browser = profile.start();
    let mut expected = all("keptmark");
    expected[3] = json!(false);
    assert_eq!(read(&browser, &kept), expected);
    assert_eq!(read(&browser, &erased), nothing);
    let change = json!({ "site": KEPT, "list": "kept", "included": false });
    browser.send("set-site", change);
    browser.close();
    assert!(!profile.data().join("engine").exists());
    assert_eq!(holders_of(&profile.data(), "keptmark"), [""; 0]);
}

/// The cache goes away in any case, and nothing is lost when Brume is cut.
#[test]
fn every_site_stays_until_the_user_wants_to_forget_again() {
    let site = site();
    let (kept, other) = (site.url_of(KEPT, "/s"), site.url_of(ERASED, "/s"));
    let profile = Profile::new("", json!({ "forgetSites": false, "keptSites": [KEPT] }));
    let browser = profile.start();
    store(&browser, &kept, "keptmark");
    store(&browser, &other, "erasedmark");
    browser.close();
    let without_cache = |name: &str| {
        let mut expected = all(name);
        expected[3] = json!(false);
        expected
    };
    for name in ["keptmark", "erasedmark"] {
        assert_eq!(
            kinds_on_disk(&profile, name, ALL_KINDS),
            KEPT_KINDS,
            "{name}"
        );
    }
    // The disk is not read again: the engine can press what it writes there.
    let is_there = |browser: &Browser| {
        assert_eq!(read(browser, &kept), without_cache("keptmark"));
        assert_eq!(read(browser, &other), without_cache("erasedmark"));
    };
    let browser = profile.start();
    is_there(&browser);
    browser.kill();
    let browser = profile.start();
    is_there(&browser);
    // The choice counts from this close.
    browser.set("forgetSites", json!(true));
    browser.close();
    assert_eq!(holders_of(&profile.data(), "erasedmark"), [""; 0]);
    let browser = profile.start();
    assert_eq!(read(&browser, &kept), without_cache("keptmark"));
    assert_eq!(read(&browser, &other), json!(["", null, null, false]));
    browser.close();
}

#[test]
fn a_killed_browser_is_cleaned_at_the_next_start() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    store(&browser, &site.url_of(ERASED, "/s"), "erasedmark");
    browser.kill();
    // Proves that the search finds each kind of data when it is there.
    assert_eq!(kinds_on_disk(&profile, "erasedmark", ALL_KINDS), ALL_KINDS);

    // Killed too, so that only the start can have erased something.
    profile.start().kill();
    assert_eq!(holders_of(&profile.data(), "erasedmark"), [""; 0]);
}

#[test]
fn a_start_that_is_cut_while_it_erases_leaves_nothing_for_the_next_one() {
    let profile = Profile::new("", json!({}));
    let engine = profile.data().join("engine");
    let leftovers = || {
        let entries = fs::read_dir(profile.data()).unwrap();
        let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        names
            .filter(|name| name.starts_with("engine"))
            .collect::<Vec<_>>()
    };
    let is_moved = || {
        leftovers()
            .iter()
            .any(|name| name.starts_with("engine.gone-"))
    };
    let mut cuts = 0;
    for _ in 0..5 {
        // Long enough to delete for the start to be cut meanwhile.
        for number in 0..3000 {
            let folder = engine.join((number / 100).to_string());
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(number.to_string()), "cutmark").unwrap();
        }
        profile.start_and_kill(is_moved);
        cuts += usize::from(is_moved());
    }
    assert!(cuts > 0, "the deletion was never cut");
    // The next start erases it while it opens, and the end waits for this.
    profile.start().close();
    assert_eq!(leftovers(), [""; 0]);
    assert_eq!(holders_of(&profile.data(), "cutmark"), [""; 0]);
}
