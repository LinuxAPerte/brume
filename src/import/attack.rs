//! Profiles and files made to harm.

use std::{fs, sync::mpsc, thread, time::Duration};

use rusqlite::Connection;

use super::*;
use crate::storage::sqlite::attack::folder;

/// Reads a profile of Firefox on another thread, and gives what comes out before the time is over.
fn read(name: &str, sql: &str) -> Result<Found, ReadError> {
    let profile = folder(name);
    let db = Connection::open(profile.join("places.sqlite")).unwrap();
    db.execute_batch("PRAGMA journal_mode=delete; BEGIN")
        .unwrap();
    db.execute_batch(sql).unwrap();
    db.execute_batch("COMMIT").unwrap();
    drop(db);
    let (say, hear) = mpsc::channel();
    let path = profile.to_path_buf();
    thread::spawn(move || {
        let copies = Snapshot::new(path.join("copies")).unwrap();
        let found = firefox::read(&path, &copies, 0);
        let _ = say.send(found);
    });
    hear.recv_timeout(Duration::from_secs(60))
        .expect("it never ends")
}

fn bytes(found: &[Bookmark]) -> usize {
    let size = |one: &Bookmark| one.url.len() + one.title.len() + one.folder.len();
    found.iter().map(size).sum()
}

const PLACES: &str = "CREATE TABLE moz_places(id INTEGER PRIMARY KEY, url TEXT, title TEXT, visit_count INTEGER, last_visit_date INTEGER, hidden INTEGER);";

/// A column `id` that is not unique: every folder has two children that are itself.
#[test]
fn folders_that_double() {
    let marks = "CREATE TABLE moz_bookmarks(id INTEGER, type INTEGER, fk INTEGER, parent INTEGER, position INTEGER, title TEXT, guid TEXT);
        INSERT INTO moz_bookmarks VALUES (1, 2, NULL, 0, 0, '', 'menu________');";
    let turns = "INSERT INTO moz_bookmarks VALUES (1, 2, NULL, 1, 0, 'x', 'a'), (1, 2, NULL, 1, 0, 'x', 'b');";
    let page = "INSERT INTO moz_places VALUES (1, 'http://a.test/', '', 1, 1, 0);
        INSERT INTO moz_bookmarks VALUES (2, 1, 1, 1, 1, 'page', 'c'), (2, 1, 1, 1, 1, 'again', 'd');";
    let found = read("folders", &format!("{PLACES}{marks}{turns}{page}")).unwrap();
    assert_eq!(found.bookmarks.len(), 1);
    assert_eq!(found.bookmarks[0].folder, "");
}

#[test]
fn one_address_for_many_bookmarks() {
    let marks = "CREATE TABLE moz_bookmarks(id INTEGER PRIMARY KEY, type INTEGER, fk INTEGER, parent INTEGER, position INTEGER, title TEXT, guid TEXT);
        INSERT INTO moz_bookmarks VALUES (1, 2, NULL, 0, 0, '', 'menu________');";
    let page = format!(
        "INSERT INTO moz_places VALUES (1, 'http://a.test/{}', '', 1, 1, 0);",
        "x".repeat(300_000)
    );
    let many = "WITH RECURSIVE n(i) AS (SELECT 2 UNION ALL SELECT i + 1 FROM n WHERE i < 5000) INSERT INTO moz_bookmarks SELECT i, 1, 1, 1, i, '', NULL FROM n;";
    let found = read("addresses", &format!("{PLACES}{marks}{page}{many}")).unwrap();
    assert_eq!((found.bookmarks.len(), found.visits.len()), (0, 0));

    // The longest address that is taken, many times: the file gives too much, and it is said.
    let page = page.replace(&"x".repeat(300_000), &"x".repeat(8000));
    let found = read("shorter", &format!("{PLACES}{marks}{page}{many}")).unwrap();
    assert_eq!(found.bookmarks.len(), 4999);
    let many = many.replace("5000", "20000");
    let found = read("many", &format!("{PLACES}{marks}{page}{many}"));
    assert_eq!(found.err(), Some(ReadError::Damaged));
}

/// Thousands of times the same long name of folder, in the file of Chromium.
#[test]
fn one_folder_name_for_many_bookmarks() {
    let profile = folder("chromium");
    let page = r#"{"type":"url","name":"a","url":"http://a.test/"}"#;
    let pages = vec![page; 5000].join(",");
    let name = "x".repeat(300_000);
    let text = format!(
        r#"{{"roots":{{"bookmark_bar":{{"type":"folder","name":"","children":[{{"type":"folder","name":"{name}","children":[{pages}]}}]}}}}}}"#
    );
    fs::write(profile.join("Bookmarks"), &text).unwrap();
    let copies = Snapshot::new(profile.join("copies")).unwrap();
    let found = chromium::read(&profile, &copies).unwrap();
    assert_eq!(found.bookmarks.len(), 5000);
    assert!(bytes(&found.bookmarks) < 5000 * 600);

    // Folders in folders: each bookmark repeats their names.
    let start = format!(
        r#"{{"type":"folder","name":"{}","children":["#,
        "x".repeat(200)
    );
    let pages = vec![page; 50_000].join(",");
    let text = format!(
        r#"{{"roots":{{"other":{}{pages}{}}}}}"#,
        start.repeat(50),
        "]}".repeat(50)
    );
    fs::write(profile.join("Bookmarks"), &text).unwrap();
    let found = chromium::read(&profile, &copies).unwrap();
    assert_eq!(found.bookmarks.len(), 50_000);
    assert!(bytes(&found.bookmarks) < 50_000 * 1100);
}

#[test]
fn hostile_csv() {
    let top = folder("csv");
    let head = "url,username,password\n";
    for (name, text) in [
        (
            "many short lines",
            format!("{head}{}", "a\n".repeat(4_000_000)),
        ),
        (
            "one line of commas",
            format!("{head}{}", ",".repeat(8_000_000)),
        ),
        (
            "a header of commas",
            format!("url,username,password{}\n", ",".repeat(8_000_000)),
        ),
        (
            "a quote never closed",
            format!("{head}\"{}", "x\n".repeat(4_000_000)),
        ),
        (
            "nothing but quotes",
            format!("{head}{}", "\"".repeat(8_000_000)),
        ),
        (
            "a formula",
            format!(
                "{head}https://a.test,=cmd|' /C calc'!A0,p\nhttps://a.test\\@b.test,u,p\nhttps://a.test@b.test/,u,p\njavascript:1,u,p\nhttp://a.test,u,p\n"
            ),
        ),
    ] {
        let path = top.join("p.csv");
        fs::write(&path, &text).unwrap();
        let start = std::time::Instant::now();
        let found = passwords::read(&path).ok();
        let origins: Vec<_> = found
            .iter()
            .flat_map(|found| &found.logins)
            .map(|login| &login.origin)
            .collect();
        println!(
            "{name}: {origins:?}, {:?} refused, {:?}",
            found.as_ref().map(|found| found.refused.len()),
            start.elapsed()
        );
        assert!(start.elapsed() < Duration::from_secs(60), "{name}");
    }
}

/// Firefox changes the file of the icons with the one of the pages, in a log. It is killed in the middle.
#[test]
fn the_icons_of_firefox_do_not_prevent_the_import() {
    let profile = folder("icons");
    let db = Connection::open(profile.join("places.sqlite")).unwrap();
    let icons = profile.join("favicons.sqlite");
    db.execute("ATTACH ?1 AS favicons", [icons.to_str().unwrap()])
        .unwrap();
    db.execute_batch(&format!(
        "PRAGMA journal_mode=wal; PRAGMA favicons.journal_mode=wal; {PLACES}
         CREATE TABLE moz_bookmarks(id INTEGER PRIMARY KEY, type INTEGER, fk INTEGER, parent INTEGER, position INTEGER, title TEXT, guid TEXT);
         CREATE TABLE favicons.moz_icons(id INTEGER PRIMARY KEY, data BLOB);
         BEGIN;
         INSERT INTO moz_places VALUES (1, 'http://a.test/', 'a', 1, 1000000, 0);
         INSERT INTO moz_bookmarks VALUES (1, 2, NULL, 0, 0, '', 'menu________'), (2, 1, 1, 1, 0, 'a', 'x');
         INSERT INTO moz_icons VALUES (1, zeroblob(100000));
         COMMIT;
         PRAGMA cache_size=5; BEGIN; UPDATE moz_places SET title = 'b'; UPDATE moz_icons SET data = zeroblob(200000);"
    )).unwrap();
    assert!(
        fs::metadata(profile.join("places.sqlite-wal"))
            .unwrap()
            .len()
            > 0
    );
    let copies = Snapshot::new(profile.join("copies")).unwrap();
    let found = firefox::read(&profile, &copies, 0).unwrap();
    assert_eq!((found.bookmarks.len(), found.visits.len()), (1, 1));
    assert_eq!(found.visits[0].title, "a");
}

/// The same change without a log, which Firefox never does: nothing is imported, rather than half of it.
#[test]
fn a_change_of_several_files_is_refused() {
    let profile = folder("several");
    let db = Connection::open(profile.join("places.sqlite")).unwrap();
    db.execute(
        "ATTACH ?1 AS other",
        [profile.join("other").to_str().unwrap()],
    )
    .unwrap();
    db.execute_batch(&format!("{PLACES} CREATE TABLE moz_bookmarks(id INTEGER PRIMARY KEY, type, fk, parent, position, title, guid); CREATE TABLE other.o(x); BEGIN; INSERT INTO moz_places VALUES (1, 'http://a.test/', 'a', 1, 1, 0); INSERT INTO o VALUES (1); COMMIT;")).unwrap();
    // What SQLite leaves if it stops just before the end of such a change.
    let journal = profile.join("places.sqlite-journal");
    let size = fs::metadata(profile.join("places.sqlite")).unwrap().len();
    let mut content = vec![0u8; 512];
    content[..8].copy_from_slice(&[0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7]);
    for (at, value) in [(16, size as u32 / 4096), (20, 512), (24, 4096)] {
        content[at..at + 4].copy_from_slice(&value.to_be_bytes());
    }
    let name = profile
        .join("places.sqlite-mj0123")
        .to_str()
        .unwrap()
        .to_owned();
    content.extend(name.as_bytes());
    content.extend((name.len() as u32).to_be_bytes());
    content.extend(
        name.bytes()
            .map(|byte| byte as i8 as u32)
            .fold(0u32, u32::wrapping_add)
            .to_be_bytes(),
    );
    content.extend([0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7]);
    fs::write(&journal, content).unwrap();
    let copies = Snapshot::new(profile.join("copies")).unwrap();
    assert_eq!(
        firefox::read(&profile, &copies, 0).err(),
        Some(ReadError::Damaged)
    );
    fs::remove_file(journal).unwrap();
    assert_eq!(firefox::read(&profile, &copies, 0).unwrap().visits.len(), 1);
}
