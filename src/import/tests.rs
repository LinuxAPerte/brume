//! Every profile here is made up by the tests.

use std::{collections::BTreeSet, fs, path::Path};

use rusqlite::Connection;

use super::*;

const NOW: i64 = 1_800_000_000;

/// Folders of a user who has four browsers.
struct User {
    folder: PathBuf,
    roots: Roots,
}

impl User {
    fn new(name: &str) -> Self {
        let name = format!("brume-import-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        let roots = Roots::new(Some(&folder)).unwrap();
        Self { folder, roots }
    }

    fn chromium(&self, browser: Browser, profile: &str) -> PathBuf {
        let mut folders = self.roots.chromium().into_iter();
        let (_, folder) = folders.find(|(known, _)| *known == browser).unwrap();
        let folder = folder.join(profile);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn firefox(&self) -> PathBuf {
        let root = self.roots.firefox().remove(0);
        let folder = root.join("Profiles").join("x.default");
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            root.join("profiles.ini"),
            "[Install1]\nDefault=Profiles/x.default\n\n[Profile1]\nName=vide\nIsRelative=1\n\
             Path=Profiles/none\n\n[Profile0]\nName=été\nIsRelative=1\nPath=Profiles/x.default\n",
        )
        .unwrap();
        folder
    }

    fn read(&self, source: &Source) -> Result<Found, ReadError> {
        read(source, self.folder.join("copies"), NOW)
    }

    fn has_copies(&self) -> bool {
        self.folder.join("copies").exists()
    }
}

impl Drop for User {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

const BOOKMARKS: &str = r#"{"roots": {
    "bookmark_bar": {"type": "folder", "name": "Bar", "children": [
        {"type": "url", "name": "Ann", "url": "https://ann-example.com/"},
        {"type": "folder", "name": "A/B", "children": [
            {"type": "folder", "name": "été", "children": [
                {"type": "url", "name": "Deep", "url": "https://www.deep-example.com/x"}]}]},
        {"type": "url", "name": "Again", "url": "https://ann-example.com/"},
        {"type": "url", "name": "Script", "url": "javascript:alert(1)"}]},
    "other": {"children": [{"name": "Settings", "url": "chrome://settings/"}]}}}"#;

/// Nobody can read the file any more, as when a browser keeps it for itself.
#[cfg(windows)]
fn refuse(file: &Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    let mut options = fs::File::options();
    options.read(true).share_mode(0).open(file).unwrap()
}

#[cfg(unix)]
fn refuse(file: &Path) -> fs::File {
    use std::os::unix::fs::PermissionsExt;
    let opened = fs::File::open(file).unwrap();
    opened
        .set_permissions(fs::Permissions::from_mode(0o0))
        .unwrap();
    opened
}

fn write_history(profile: &Path) -> Connection {
    let database = Connection::open(profile.join("History")).unwrap();
    database
        .execute_batch(
            "CREATE TABLE urls (id INTEGER PRIMARY KEY, url LONGVARCHAR, title LONGVARCHAR,
               visit_count INTEGER, typed_count INTEGER, last_visit_time INTEGER, hidden INTEGER);
             INSERT INTO urls VALUES
               (1, 'https://ann-example.com/a#one', 'Old', 2, 0, 13400000000000000, 0),
               (2, 'https://user:secret@ann-example.com/a#two', 'New', 3, 0, 13400000001000000, 0),
               (3, 'https://ad.tracker-example.com/click?u=1', 'Ad', 9, 0, 13400000000000000, 0),
               (4, 'https://hidden-example.com/', 'Frame', 1, 0, 13400000000000000, 1),
               (5, 'chrome://version/', 'Version', 1, 0, 13400000000000000, 0),
               (6, NULL, 'Damaged', 1, 0, 13400000000000000, 0);",
        )
        .unwrap();
    database
}

#[test]
fn finds_the_profiles_that_have_something() {
    let user = User::new("find");
    assert!(find(&user.roots).is_empty());
    let edge = user.chromium(Browser::Edge, "Default");
    fs::write(edge.join("Bookmarks"), BOOKMARKS).unwrap();
    let state = r#"{"os_crypt": {"encrypted_key": "x"},
        "profile": {"info_cache": {"Profile 2": {"name": "Travail"}}}}"#;
    let chrome = user.chromium(Browser::Chrome, "Profile 2");
    fs::write(chrome.join("History"), "").unwrap();
    fs::write(chrome.with_file_name("Local State"), state).unwrap();
    fs::write(
        user.chromium(Browser::Chrome, "System Profile")
            .join("History"),
        "",
    )
    .unwrap();
    user.chromium(Browser::Brave, "Default");
    fs::write(user.firefox().join("places.sqlite"), "").unwrap();

    let found: Vec<_> = find(&user.roots)
        .into_iter()
        .map(|source| (source.browser, source.profile))
        .collect();
    let expected = [
        (Browser::Chrome, "Travail"),
        (Browser::Edge, "Default"),
        (Browser::Firefox, "été"),
    ];
    assert_eq!(
        found,
        expected.map(|(browser, name)| (browser, name.into()))
    );
}

#[test]
fn chromium_gives_its_bookmarks_and_history_but_keeps_its_secrets() {
    let user = User::new("chromium");
    let profile = user.chromium(Browser::Chrome, "Default");
    fs::write(profile.join("Bookmarks"), BOOKMARKS).unwrap();
    // The browser is open: the last changes are not in the main file yet.
    let database = write_history(&profile);
    database.pragma_update(None, "journal_mode", "wal").unwrap();
    database
        .execute(
            "INSERT INTO urls VALUES (7, 'http://bob-example.com/', NULL, 1, 0, 13400000000000000, 0)",
            [],
        )
        .unwrap();
    // Opening these files would fail, because nobody else may.
    fs::create_dir_all(profile.join("Network")).unwrap();
    let secrets = ["Login Data", "Network/Cookies"].map(|name| {
        fs::write(profile.join(name), "").unwrap();
        refuse(&profile.join(name))
    });
    let before = fs::read(profile.join("History")).unwrap();

    let found = user.read(&find(&user.roots)[0]).unwrap();
    assert!(found.cookies.is_none() && !user.has_copies());
    assert!(found.has_bar);
    assert_eq!(fs::read(profile.join("History")).unwrap(), before);
    drop(secrets);

    let preview = Preview::new(found, |site| site == "tracker-example.com");
    assert_eq!((preview.left_out, preview.duplicates), (4, 1));
    let rows: Vec<_> = preview
        .sites
        .iter()
        .map(|row| {
            (
                &row.site[..],
                row.bookmarks,
                row.pages,
                row.visits,
                row.is_tracker,
            )
        })
        .collect();
    let expected = [
        ("ann-example.com", 1, 1, 5, false),
        ("deep-example.com", 1, 0, 0, false),
        ("tracker-example.com", 0, 1, 9, true),
        ("bob-example.com", 0, 1, 1, false),
    ];
    assert_eq!(rows, expected);

    let chosen = BTreeSet::from(["ann-example.com".to_owned(), "deep-example.com".to_owned()]);
    let found = preview.choose(&chosen);
    let folders: Vec<_> = found
        .bookmarks
        .iter()
        .map(|bookmark| &bookmark.folder[..])
        .collect();
    assert_eq!(folders, ["", "A-B/été"]);
    let visit = Visit {
        url: "https://ann-example.com/a".into(),
        title: "New".into(),
        count: 5,
        last: 13_400_000_001 - 11_644_473_600,
    };
    assert_eq!(found.visits, [visit]);
}

#[test]
fn bookmarks_that_were_not_in_the_bar_do_not_make_one() {
    let user = User::new("no-bar");
    let profile = user.chromium(Browser::Edge, "Default");
    let bookmarks = BOOKMARKS
        .replace("bookmark_bar", "none")
        .replace("chrome://settings/", "https://other-example.com/");
    fs::write(profile.join("Bookmarks"), bookmarks).unwrap();
    let found = user.read(&find(&user.roots)[0]).unwrap();
    assert_eq!(found.bookmarks.len(), 1);
    assert!(!found.has_bar);
}

#[test]
fn firefox_also_gives_its_cookies() {
    let user = User::new("firefox");
    let profile = user.firefox();
    let places = Connection::open(profile.join("places.sqlite")).unwrap();
    places
        .execute_batch(
            "CREATE TABLE moz_places (id INTEGER PRIMARY KEY, url LONGVARCHAR, title LONGVARCHAR,
               visit_count INTEGER, hidden INTEGER, last_visit_date INTEGER);
             CREATE TABLE moz_bookmarks (id INTEGER PRIMARY KEY, type INTEGER, fk INTEGER,
               parent INTEGER, position INTEGER, title LONGVARCHAR, guid TEXT);
             INSERT INTO moz_places VALUES
               (1, 'https://ann-example.com/', 'Ann', 4, 0, 1755000000000000),
               (2, 'https://never-example.com/', 'Never', 0, 0, NULL);
             INSERT INTO moz_bookmarks VALUES
               (1, 2, NULL, 0, 0, '', 'root________'), (2, 2, NULL, 1, 0, 'menu', 'menu________'),
               (3, 2, NULL, 1, 1, 'toolbar', 'toolbar_____'), (4, 2, NULL, 1, 2, 'tags', 'tags________'),
               (5, 1, 1, 3, 1, 'Ann', 'a'), (6, 2, NULL, 3, 0, 'Dossier', 'b'), (7, 1, 2, 6, 0, NULL, 'c'),
               (8, 3, NULL, 3, 2, NULL, 'd'), (9, 2, NULL, 4, 0, 'tag', 'e'), (10, 1, 1, 9, 0, NULL, 'f'),
               (11, 2, NULL, 12, 0, 'loop', 'g'), (12, 2, NULL, 11, 0, 'loop', 'menu________');",
        )
        .unwrap();
    drop(places);
    let cookies = Connection::open(profile.join("cookies.sqlite")).unwrap();
    cookies
        .execute_batch(
            "CREATE TABLE moz_cookies (id INTEGER PRIMARY KEY, originAttributes TEXT, name TEXT,
               value TEXT, host TEXT, path TEXT, expiry INTEGER, isSecure INTEGER, isHttpOnly INTEGER,
               sameSite INTEGER);
             INSERT INTO moz_cookies VALUES
               (1, '', 'sid', 'v', 'www.ann-example.com', '/', 1900000000, 1, 1, 2),
               (2, '', 'all', 'v', '.ann-example.com', '/x', 1900000000000, 1, 0, 0),
               (3, '', 'old', 'v', '.ann-example.com', '/', 1700000000, 1, 0, 0),
               (4, '^userContextId=1', 'work', 'v', '.ann-example.com', '/', 1900000000, 1, 0, 0),
               (5, '', 'ad', 'v', '.tracker-example.com', '/', 1900000000, 0, 0, 256);",
        )
        .unwrap();

    let found = user.read(&find(&user.roots)[0]).unwrap();
    let bookmarks: Vec<_> = found
        .bookmarks
        .iter()
        .map(|bookmark| (&bookmark.url[..], &bookmark.folder[..]))
        .collect();
    let expected = [
        ("https://never-example.com/", "Dossier"),
        ("https://ann-example.com/", ""),
    ];
    assert_eq!(bookmarks, expected);
    assert!(found.has_bar);
    assert_eq!(found.visits.len(), 1);
    assert_eq!(found.visits[0].last, 1_755_000_000);
    let names: Vec<_> = found
        .cookies
        .iter()
        .flatten()
        .map(|cookie| (&cookie.name[..], cookie.expires, cookie.same_site))
        .collect();
    let expected = [
        ("sid", 1_900_000_000, SameSite::Strict),
        ("all", 1_900_000_000, SameSite::None),
        ("ad", 1_900_000_000, SameSite::Lax),
    ];
    assert_eq!(names, expected);

    let preview = Preview::new(found, |site| site == "tracker-example.com");
    let chosen = preview.choose(&BTreeSet::from(["ann-example.com".to_owned()]));
    assert_eq!(chosen.cookies.unwrap().len(), 2);
}

#[test]
fn says_why_a_browser_cannot_be_read() {
    let user = User::new("errors");
    let profile = user.chromium(Browser::Chrome, "Default");
    let source = |user: &User| find(&user.roots).remove(0);
    fs::write(
        profile.join("History"),
        "not a database at all, but long enough to be read",
    )
    .unwrap();
    assert_eq!(user.read(&source(&user)).err(), Some(ReadError::Damaged));
    fs::write(profile.join("Bookmarks"), "{").unwrap();
    assert_eq!(user.read(&source(&user)).err(), Some(ReadError::Damaged));
    let locked = refuse(&profile.join("Bookmarks"));
    // On Linux no browser can keep its files to itself: a refusal comes from the rights of the file.
    let refused = if cfg!(windows) {
        ReadError::Busy
    } else {
        ReadError::Damaged
    };
    assert_eq!(user.read(&source(&user)).err(), Some(refused));
    drop(locked);
    assert!(!user.has_copies());
}
