//! Data brought from other browsers. Their profiles are made up here.

use std::{
    collections::BTreeMap,
    fs,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

use rusqlite::Connection;
use serde_json::{Value, json};

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{
        Answer::{Image, Page},
        Site,
    },
    settings_pages::{in_each_style, open_settings},
};

const YEAR_2100: i64 = 4_102_444_800;

pub fn chrome(profile: &Profile, address: &str) -> PathBuf {
    let folder = profile
        .browsers()
        .join(r"Local\Google\Chrome\User Data\Default");
    fs::create_dir_all(folder.join("Network")).unwrap();
    let bookmarks = json!({ "roots": { "bookmark_bar": { "children": [
        { "name": "Kept", "url": address },
        { "name": "Script", "url": "javascript:alert(1)" },
        { "name": "Trip", "children": [{ "name": "Boat", "url": "https://boat-example.com/" }] },
    ] } } });
    fs::write(folder.join("Bookmarks"), bookmarks.to_string()).unwrap();
    let history = Connection::open(folder.join("History")).unwrap();
    history
        .execute_batch(
            "CREATE TABLE urls (id INTEGER PRIMARY KEY, url LONGVARCHAR, title LONGVARCHAR,
               visit_count INTEGER, last_visit_time INTEGER, hidden INTEGER);
             INSERT INTO urls VALUES
               (1, 'https://boat-example.com/harbour', 'Harbour', 5, 13400000000000000, 0),
               (2, 'https://ads-example.com/click', 'Click', 5, 13400000000000000, 0),
               (3, 'https://other-example.com/harbour', 'Other', 5, 13400000000000000, 0);",
        )
        .unwrap();
    folder
}

pub fn firefox(profile: &Profile, cookies: &[(&str, &str, &str, bool)]) {
    let root = profile.browsers().join(r"Roaming\Mozilla\Firefox");
    let folder = root.join("made-up");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        root.join("profiles.ini"),
        "[Profile0]\nName=me\nPath=made-up\n",
    )
    .unwrap();
    let places = Connection::open(folder.join("places.sqlite")).unwrap();
    places
        .execute_batch(
            "CREATE TABLE moz_places (id INTEGER PRIMARY KEY, url LONGVARCHAR, title LONGVARCHAR,
               visit_count INTEGER, hidden INTEGER, last_visit_date INTEGER);
             CREATE TABLE moz_bookmarks (id INTEGER PRIMARY KEY, type INTEGER, fk INTEGER,
               parent INTEGER, position INTEGER, title LONGVARCHAR, guid TEXT);",
        )
        .unwrap();
    let database = Connection::open(folder.join("cookies.sqlite")).unwrap();
    database
        .execute_batch(
            "CREATE TABLE moz_cookies (id INTEGER PRIMARY KEY, originAttributes TEXT, name TEXT,
               value TEXT, host TEXT, path TEXT, expiry INTEGER, isSecure INTEGER, isHttpOnly INTEGER,
               sameSite INTEGER);",
        )
        .unwrap();
    for (name, value, host, is_secure) in cookies {
        let same_site = if *is_secure { 0 } else { 1 };
        database
            .execute(
                "INSERT INTO moz_cookies VALUES (NULL, '', ?1, ?2, ?3, '/', ?4, ?5, ?5, ?6)",
                (name, value, host, YEAR_2100, is_secure, same_site),
            )
            .unwrap();
    }
}

fn step(browser: &Browser, name: &str) {
    browser.until(&format!("S.import.step.name === '{name}'"));
}

pub fn preview(browser: &Browser) {
    browser.send("import", json!({ "step": "start" }));
    step(browser, "sources");
    browser.send("import", json!({ "step": "read", "source": 0 }));
    step(browser, "preview");
}

pub fn confirm(browser: &Browser, sites: &[&str]) -> Value {
    let choice = json!({ "step": "confirm", "sites": sites, "keep": true });
    browser.send("import", choice);
    step(browser, "done");
    browser.get("S.import.step.summary")
}

/// Cookies of the pages: name, value, host and flags.
pub fn cookies(browser: &Browser, page: &str) -> Vec<String> {
    let answer = browser.page(page).call("Network.getAllCookies", json!({}));
    let mut cookies: Vec<_> = (answer["cookies"].as_array().unwrap().iter())
        .map(|cookie| {
            let text = |name: &str| cookie[name].as_str().unwrap_or("-").to_owned();
            format!(
                "{} {} {} {} {} {}",
                text("name"),
                text("value"),
                text("domain"),
                text("sameSite"),
                cookie["secure"],
                cookie["httpOnly"]
            )
        })
        .collect();
    cookies.sort();
    cookies
}

/// Every file of a folder with its content and the time of its last change.
fn files(folder: &Path) -> BTreeMap<PathBuf, (Vec<u8>, std::time::SystemTime)> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            let time = entry.metadata().unwrap().modified().unwrap();
            found.insert(path.clone(), (fs::read(&path).unwrap(), time));
        }
    }
    found
}

#[test]
fn chosen_sites_arrive_from_chrome_which_is_not_touched() {
    let site = Site::start(&[("/", Page("<title>Kept</title>"))]);
    let profile = Profile::new("||ads-example.com^", json!({}));
    let folder = chrome(&profile, &site.url("/"));
    let before = files(&profile.browsers());
    // Nobody can open these files, and Brume does not even try.
    let secrets = ["Login Data", r"Network\Cookies"].map(|name| {
        let mut options = fs::File::options();
        options.write(true).create(true).share_mode(0);
        options.open(folder.join(name)).unwrap()
    });
    let browser = profile.start();
    preview(&browser);
    let rows = "S.import.step.preview.sites.map((row) => [row.site, row.isTracker])";
    let expected = json!([
        ["boat-example.com", false],
        ["127.0.0.1", false],
        ["ads-example.com", true],
        ["other-example.com", false],
    ]);
    assert_eq!(browser.get(rows), expected);

    let summary = confirm(
        &browser,
        &["127.0.0.1", "boat-example.com", "never-offered.com"],
    );
    let numbers = ["bookmarks", "pages", "cookies", "kept"].map(|name| summary[name].clone());
    assert_eq!(numbers, [2, 1, 0, 2].map(|number| json!(number)));
    assert_eq!(summary["signIn"], json!(["boat-example.com", "127.0.0.1"]));
    let bookmarks = "S.bookmarks.map((one) => [one.title, one.folder])";
    assert_eq!(
        browser.get(bookmarks),
        json!([["Kept", ""], ["Boat", "Trip"]])
    );
    let kept = "S.settings.keptSites";
    assert_eq!(browser.get(kept), json!(["127.0.0.1", "boat-example.com"]));

    // The imported history is only used by the suggestions.
    browser.run("new-tab");
    if browser.is_native() {
        wait_until("the field", || browser.has_part("Search"));
        browser.type_in_bars("harbour", "harbour");
        wait_until("the suggestion", || {
            let lines = browser.names_of("Result(");
            lines.len() == 2 && lines[1].contains("boat-example.com")
        });
    } else {
        let field = "document.getElementById('search-field')";
        let typing = format!(
            "{field}.focus(), {field}.value = 'harbour',
             {field}.dispatchEvent(new Event('input', {{ bubbles: true }}))"
        );
        browser.interface().eval(&typing);
        browser.until("document.querySelectorAll('.result').length === 2");
        browser.until(
            "document.querySelectorAll('.result')[1].textContent.includes('boat-example.com')",
        );
    }

    drop(secrets);
    for name in ["Login Data", r"Network\Cookies"] {
        fs::remove_file(folder.join(name)).unwrap();
    }
    assert_eq!(files(&profile.browsers()), before);
    assert!(!profile.data().join("import").exists());
    browser.close();
}

/// The icon tells which site was visited.
#[test]
fn the_bar_of_the_other_browser_is_proposed_once() {
    for settings in in_each_style(json!({ "language": "english" })) {
        let profile = Profile::new("", settings);
        chrome(&profile, "https://kept.test/");
        let browser = profile.start_with(&["--web"]);
        let interface = open_settings(&browser, "Import");
        let bring = || {
            preview(&browser);
            confirm(&browser, &["kept.test", "boat-example.com"])
        };
        assert_eq!(bring()["offersBar"], true);
        let bar = "document.querySelector('.favourites-bar')";
        assert_eq!(interface.eval(&format!("{bar} === null")), true);
        interface.until("document.querySelector('.import-left')");
        interface.click("#import-bar");
        interface.until(&format!("{bar}?.textContent.includes('Kept')"));
        // The row stays, and takes the bar away again.
        interface.click("#import-bar");
        interface.until(&format!("{bar} === null"));
        browser.send("import", json!({ "step": "close" }));
        assert_eq!(bring()["offersBar"], false);
        interface.until(
            "document.querySelector('.import-left') && !document.querySelector('#import-bar')",
        );
        browser.close();
    }
}

#[test]
fn an_import_that_is_undone_takes_its_icons_with_it() {
    let site = Site::start(&[
        (
            "/",
            Page("<title>Kept</title><link rel=icon href=/icon.png>"),
        ),
        ("/icon.png", Image),
    ]);
    let profile = Profile::new("", json!({}));
    chrome(&profile, &site.url("/"));
    let icons = || fs::read_dir(profile.data().join("icons")).map_or(0, Iterator::count);
    let browser = profile.start();
    preview(&browser);
    let summary = confirm(&browser, &["127.0.0.1"]);
    browser.open(&site.url("/"));
    wait_until("the icon is kept", || icons() == 1);
    browser.send("import", json!({ "step": "undo", "id": summary["id"] }));
    browser.until("S.import.records.length === 0 && S.bookmarks.length === 0");
    assert_eq!(icons(), 0);
    browser.close();
}

#[test]
fn an_import_stays_after_a_restart_and_can_be_undone() {
    let site = Site::start(&[("/", Page("<title>Kept</title>"))]);
    let profile = Profile::new("", json!({}));
    chrome(&profile, &site.url("/"));
    let browser = profile.start();
    // This one was there first.
    let mine = json!({ "title": "Mine", "url": site.url("/"), "folder": "" });
    browser.send("add-bookmark", mine);
    let kept = json!({ "site": "127.0.0.1", "list": "kept", "included": true });
    browser.send("set-site", kept);
    preview(&browser);
    let summary = confirm(&browser, &["127.0.0.1", "boat-example.com"]);
    assert_eq!(
        (&summary["bookmarks"], &summary["known"]),
        (&json!(1), &json!(1))
    );
    browser.close();

    let browser = profile.start();
    browser.until("S.import.records.length === 1 && S.import.pages === 1");
    // The same import again has nothing to add.
    preview(&browser);
    let summary = confirm(&browser, &["127.0.0.1", "boat-example.com"]);
    assert_eq!(
        (&summary["bookmarks"], &summary["pages"]),
        (&json!(0), &json!(0))
    );
    browser.send("import", json!({ "step": "undo", "id": summary["id"] }));
    browser.until("S.import.records.length === 1 && S.bookmarks.length === 2");

    browser.send("import", json!({ "step": "undo", "id": 1 }));
    browser.until("S.import.records.length === 0 && S.import.pages === 0");
    assert_eq!(
        browser.get("S.bookmarks.map((one) => one.title)"),
        json!(["Mine"])
    );
    assert_eq!(browser.get("S.settings.keptSites"), json!(["127.0.0.1"]));
    browser.close();
}

#[test]
fn the_imported_history_only_shrinks() {
    let site = Site::start(&[
        ("/", Page("<title>Kept</title>")),
        ("/new", Page("<title>New</title>")),
    ]);
    for settings in in_each_style(json!({})) {
        let profile = Profile::new("||ads-example.com^", settings);
        chrome(&profile, &site.url("/"));
        let browser = profile.start();
        preview(&browser);
        let interface = open_settings(&browser, "Import");
        let ticked = "[...document.querySelectorAll('li input')].map((box) =>
            [box.closest('label').textContent, box.checked])";
        interface.until(&format!("{ticked}.length === 4"));
        let expected = json!([
            ["boat-example.com", true],
            ["127.0.0.1", true],
            ["other-example.com", false],
            ["ads-example.com", false],
        ]);
        assert_eq!(interface.eval(ticked), expected);

        confirm(&browser, &["127.0.0.1", "boat-example.com"]);
        browser.send("import", json!({ "step": "close" }));
        let history = profile.data().join("history.bin");
        let imported = fs::read(&history).unwrap();
        // A visit is not written.
        browser.open_tab(&site.url("/new"));
        browser.run("close-tab");
        browser.until("S.page.kind === 'settings' && S.import.pages === 1");
        assert_eq!(fs::read(&history).unwrap(), imported);

        let erase =
            "[...document.querySelectorAll('button')].find((one) => one.innerText === 'Erase')";
        interface.until(erase);
        interface.eval(&format!("{erase}.click()"));
        browser.until("S.import.pages === 0");
        assert_ne!(fs::read(&history).unwrap_or_default(), imported);
        browser.close();
    }
}

#[test]
fn cookies_of_firefox_arrive_as_they_were() {
    let site = Site::start(&[("/", Page("<title>Kept</title>"))]);
    let page = site.url("/");
    let profile = Profile::new("", json!({}));
    let theirs = [
        ("mine", "theirs", "127.0.0.1", false),
        ("new", "a b=\"c\"", "127.0.0.1", false),
        ("all", "1", ".ann-example.com", true),
        ("one", "2", "www.ann-example.com", true),
        ("__Host-sid", "3", "www.ann-example.com", true),
        ("other", "4", ".bob-example.com", true),
    ];
    firefox(&profile, &theirs);
    let browser = profile.start();
    let opened = browser.open(&page);
    opened.eval("document.cookie = 'mine=ours; max-age=1000000; samesite=lax'");
    preview(&browser);
    let summary = confirm(&browser, &["127.0.0.1", "ann-example.com"]);
    assert_eq!(
        (&summary["cookies"], &summary["known"]),
        (&json!(4), &json!(1))
    );
    assert_eq!(summary["signIn"], json!([]));
    let mut expected = vec![
        "__Host-sid 3 www.ann-example.com None true true",
        "all 1 .ann-example.com None true true",
        "mine ours 127.0.0.1 Lax false false",
        "new a b=\"c\" 127.0.0.1 Lax false false",
        "one 2 www.ann-example.com None true true",
    ];
    assert_eq!(cookies(&browser, &page), expected);
    browser.close();

    // The sites are kept, and with them the ones that were just signed in.
    let browser = profile.start_at(&page);
    browser.loaded(&page);
    assert_eq!(cookies(&browser, &page), expected);
    browser.until("S.import.records.length === 1 && S.blocker.phase === 'ready'");
    browser.send("import", json!({ "step": "undo", "id": 1 }));
    browser.until("S.import.records.length === 0");
    expected.retain(|cookie| cookie.starts_with("mine"));
    crate::harness::wait_until("the cookies are gone", || {
        cookies(&browser, &page) == expected
    });
    browser.close();
}
