use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use std::{env, process, thread};

use rusqlite::{Connection, params};

use super::leveldb::{self, Entry};
use super::{LOCK_PATIENCE, Report, prune, sibling};

mod interrupted;

/// Written in all the data that must disappear.
const SECRET: &str = "badexample";

struct Engine {
    root: PathBuf,
    dir: PathBuf,
}

impl Engine {
    /// An engine folder with data of `example.com` and of other sites.
    fn new() -> Engine {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = env::temp_dir().join(format!("brume-site-data-{}-{id}", process::id()));
        let engine = Engine {
            dir: root.join("engine"),
            root,
        };
        fill(&engine.dir);
        engine
    }

    fn profile(&self) -> PathBuf {
        profile(&self.dir)
    }

    fn prune(&self) -> Report {
        prune(&self.dir, &["example.com".to_owned()], &[], "web").unwrap()
    }

    /// Names of what comes from the engine folder.
    fn leftovers(&self) -> Vec<String> {
        let entries = fs::read_dir(&self.root).unwrap();
        let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        names.filter(|name| name.starts_with("engine.")).collect()
    }

    fn assert_clean(&self) {
        assert_eq!(self.leftovers(), [""; 0]);
        for file in files(&self.root) {
            assert!(!file.to_string_lossy().contains(SECRET), "{file:?}");
            let content = fs::read(&file).unwrap();
            let found = content
                .windows(SECRET.len())
                .any(|w| w == SECRET.as_bytes());
            assert!(!found, "{file:?}");
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn profile(dir: &Path) -> PathBuf {
    dir.join("EBWebView").join("WV2Profile_web")
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            found.push(path);
        }
    }
    found
}

/// Unlike symbolic links, junctions need no privilege.
#[cfg(windows)]
fn junction(link: &Path, target: &Path) {
    let output = process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([link, target])
        .output()
        .unwrap();
    assert!(output.status.success());
}

#[cfg(unix)]
fn junction(link: &Path, target: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

fn write(path: PathBuf, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn fill(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
    let web = profile(dir);
    let state = r#"{"os_crypt":{"encrypted_key":"abc"},"profile":"badexample"}"#;
    write(dir.join("EBWebView").join("Local State"), state);
    write(web.join("History"), SECRET);
    write(
        web.join("WebStorage/4/IndexedDB/indexeddb.leveldb/000003.log"),
        SECRET,
    );
    for (origin, content) in [
        ("https_example.com_0", "kept"),
        ("https_badexample.com_0", SECRET),
        ("unexpected", SECRET),
    ] {
        let databases = web.join("IndexedDB");
        write(
            databases.join(format!("{origin}.indexeddb.leveldb/CURRENT")),
            content,
        );
        write(
            databases.join(format!("{origin}.indexeddb.blob/1/00/2")),
            content,
        );
    }
    let other = dir.join("EBWebView").join("WV2Profile_interface");
    write(
        other.join("IndexedDB/https_example.com_0.indexeddb.leveldb/CURRENT"),
        SECRET,
    );

    fs::create_dir_all(web.join("Network")).unwrap();
    fill_cookies(&web.join("Network").join("Cookies"));
    leveldb::create(&storage(dir), &storage_entries()).unwrap();
}

fn fill_cookies(path: &Path) {
    let db = Connection::open(path).unwrap();
    db.execute_batch(
        "CREATE TABLE meta(key LONGVARCHAR NOT NULL UNIQUE PRIMARY KEY, value LONGVARCHAR);
         INSERT INTO meta VALUES ('mmap_status', '-1'), ('version', '24'),
             ('last_compatible_version', '24'), ('edge_version_number', '3'),
             ('compatible_edge_version_number', '3');
         CREATE TABLE cookies(creation_utc INTEGER NOT NULL,host_key TEXT NOT NULL,
             top_frame_site_key TEXT NOT NULL,name TEXT NOT NULL,value TEXT NOT NULL,
             encrypted_value BLOB NOT NULL,path TEXT NOT NULL,expires_utc INTEGER NOT NULL,
             is_secure INTEGER NOT NULL,is_httponly INTEGER NOT NULL,
             last_access_utc INTEGER NOT NULL,has_expires INTEGER NOT NULL,
             is_persistent INTEGER NOT NULL,priority INTEGER NOT NULL,samesite INTEGER NOT NULL,
             source_scheme INTEGER NOT NULL,source_port INTEGER NOT NULL,
             last_update_utc INTEGER NOT NULL,source_type INTEGER NOT NULL,
             has_cross_site_ancestor INTEGER NOT NULL);
         CREATE UNIQUE INDEX cookies_unique_index ON cookies(host_key, top_frame_site_key,
             has_cross_site_ancestor, name, path, source_scheme, source_port);
         ALTER TABLE cookies ADD COLUMN is_edgelegacycookie INTEGER DEFAULT 0;
         ALTER TABLE cookies ADD COLUMN browser_provenance INTEGER DEFAULT 0;",
    )
    .unwrap();
    for (host, top_site, name) in [
        (".example.com", "", "kept"),
        ("www.example.com", "https://example.com", "kept"),
        ("example.com", "https://badexample.com", SECRET),
        ("badexample.com", "", "name"),
        (".www.badexample.com", "https://example.com", "name"),
    ] {
        db.execute(
            "INSERT INTO cookies VALUES (1, ?1, ?2, ?3, '', x'763130', '/', 2, 1, 1, 1, 1, 1, 1, 1,
             2, 443, 1, 1, 0, 0, 0)",
            params![host, top_site, name],
        )
        .unwrap();
    }
    // Names are bytes chosen by the site, not always valid text.
    db.execute_batch("UPDATE cookies SET name = CAST(x'6be9' AS TEXT) WHERE host_key LIKE 'www.%'")
        .unwrap();
}

fn storage(dir: &Path) -> PathBuf {
    profile(dir).join("Local Storage").join("leveldb")
}

fn storage_entries() -> Vec<Entry> {
    [
        ("VERSION", "1"),
        ("META:https://example.com", "kept"),
        ("METAACCESS:https://example.com", "kept"),
        ("_https://example.com\0\u{1}key", "kept"),
        ("_https://www.example.com:8443\0\u{1}key", "kept"),
        ("META:https://badexample.com", SECRET),
        ("METAACCESS:https://badexample.com", SECRET),
        ("_https://badexample.com\0\u{1}key", SECRET),
        (
            "_https://example.com/^0https://badexample.com\0\u{1}key",
            SECRET,
        ),
        (
            "_https://badexample.com/^0https://example.com\0\u{1}key",
            SECRET,
        ),
        ("unexpected", SECRET),
    ]
    .map(|(key, value)| (key.into(), value.into()))
    .to_vec()
}

fn everything() -> Report {
    Report {
        kept_cookies: 2,
        kept_storage_keys: 2,
        kept_databases: 1,
        dropped: Vec::new(),
    }
}

#[test]
fn keeps_only_the_allowed_sites() {
    let engine = Engine::new();
    assert_eq!(engine.prune(), everything());
    engine.assert_clean();

    let user_data = engine.dir.join("EBWebView");
    let mut kept: Vec<String> = files(&user_data)
        .iter()
        .map(|file| file.strip_prefix(&user_data).unwrap())
        .map(|file| file.to_string_lossy().replace('\\', "/"))
        .collect();
    kept.sort();
    let databases = "WV2Profile_web/IndexedDB/https_example.com_0.indexeddb";
    let storage_files = "WV2Profile_web/Local Storage/leveldb";
    assert_eq!(
        kept,
        [
            "Local State".to_owned(),
            format!("{databases}.blob/1/00/2"),
            format!("{databases}.leveldb/CURRENT"),
            format!("{storage_files}/000003.log"),
            format!("{storage_files}/CURRENT"),
            format!("{storage_files}/MANIFEST-000001"),
            "WV2Profile_web/Network/Cookies".to_owned(),
        ]
    );
    let state = fs::read_to_string(user_data.join("Local State")).unwrap();
    assert_eq!(state, r#"{"os_crypt":{"encrypted_key":"abc"}}"#);
    let entries = leveldb::read(&storage(&engine.dir)).unwrap();
    assert_eq!(entries.len(), 5);
    assert!(entries.iter().all(|(_, value)| value != SECRET.as_bytes()));

    assert_eq!(engine.prune(), everything());
    engine.assert_clean();
}

#[test]
fn deletes_the_folder_when_nothing_is_kept() {
    let engine = Engine::new();
    assert_eq!(
        prune(&engine.dir, &[], &[], "web").unwrap(),
        Report::default()
    );
    assert!(!engine.dir.exists());
    assert_eq!(
        prune(&engine.dir, &[], &[], "web").unwrap(),
        Report::default()
    );

    fill(&engine.dir);
    let unknown = ["elsewhere.org".to_owned()];
    let report = prune(&engine.dir, &unknown, &[], "web").unwrap();
    assert_eq!(report, Report::default());
    assert!(!engine.dir.exists());
    assert_eq!(engine.prune(), Report::default());

    fill(&engine.dir);
    let default_profile = prune(&engine.dir, &["example.com".to_owned()], &[], "Default").unwrap();
    assert_eq!(default_profile, Report::default());
    assert!(!engine.dir.exists());
}

#[test]
fn finishes_an_interrupted_work() {
    let engine = Engine::new();
    let (old, new) = (sibling(&engine.dir, ".old"), sibling(&engine.dir, ".new"));

    // Stopped before or while the new folder was filled.
    fs::rename(&engine.dir, &old).unwrap();
    write(new.join("EBWebView").join("Local State"), SECRET);
    assert_eq!(engine.prune(), everything());
    engine.assert_clean();

    // Stopped while the old folder was being deleted.
    write(old.join("EBWebView").join("History"), SECRET);
    assert_eq!(engine.prune(), everything());
    engine.assert_clean();

    // Leftovers of every step, with nothing allowed any more.
    fill(&old);
    fill(&new);
    assert_eq!(
        prune(&engine.dir, &[], &[], "web").unwrap(),
        Report::default()
    );
    assert_eq!(fs::read_dir(&engine.root).unwrap().count(), 0);
}

#[test]
#[cfg_attr(unix, ignore = "on Linux an open file can be erased")]
fn waits_for_locked_files_then_gives_up() {
    let engine = Engine::new();
    let history = engine.profile().join("History");

    let file = File::open(&history).unwrap();
    let unlock = thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        drop(file);
    });
    assert_eq!(engine.prune(), everything());
    unlock.join().unwrap();
    engine.assert_clean();

    fill(&engine.dir);
    let file = File::open(&history).unwrap();
    let start = std::time::Instant::now();
    prune(&engine.dir, &["example.com".to_owned()], &[], "web").unwrap_err();
    assert!(start.elapsed() >= LOCK_PATIENCE);
    assert!(history.exists());
    drop(file);
    assert_eq!(engine.prune(), everything());
    engine.assert_clean();
}

#[test]
fn handles_read_only_files() {
    let engine = Engine::new();
    for file in files(&engine.dir) {
        let mut permissions = fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&file, permissions).unwrap();
    }
    assert_eq!(engine.prune(), everything());
    engine.assert_clean();
    assert_eq!(
        prune(&engine.dir, &[], &[], "web").unwrap(),
        Report::default()
    );
    assert!(!engine.dir.exists());
}

#[test]
fn does_not_follow_links() {
    let engine = Engine::new();
    let outside = engine.root.join("outside");
    write(outside.join("file"), "outside");
    let links = [
        engine.profile().join("Cache"),
        engine
            .profile()
            .join("IndexedDB")
            .join("https_a.example.com_0.indexeddb.leveldb"),
    ];
    for link in &links {
        junction(link, &outside);
    }
    assert_eq!(engine.prune(), everything());
    engine.assert_clean();
    assert!(outside.join("file").exists());

    // The data behind such a link could not be erased.
    junction(&engine.root.join("link"), &outside);
    prune(&engine.root.join("link"), &[], &[], "web").unwrap_err();
}

/// Such a database passes the quick check of SQLite.
#[test]
fn does_not_trust_a_damaged_cookie_index() {
    let engine = Engine::new();
    let cookies = engine.profile().join("Network").join("Cookies");
    let run = |sql: &str| {
        Connection::open(&cookies)
            .unwrap()
            .execute_batch(sql)
            .unwrap()
    };
    // The host is changed while the index is hidden: the index still says `.example.com`.
    run("PRAGMA writable_schema = ON;
         CREATE TABLE hidden AS SELECT * FROM sqlite_schema WHERE name = 'cookies_unique_index';
         DELETE FROM sqlite_schema WHERE name = 'cookies_unique_index';");
    run("UPDATE cookies SET host_key = 'badexample.com', name = 'x' WHERE host_key = '.example.com';
         PRAGMA writable_schema = ON;
         INSERT INTO sqlite_schema SELECT * FROM hidden;
         DROP TABLE hidden;");
    assert_eq!(engine.prune().kept_cookies, 1);
    engine.assert_clean();
}

#[test]
#[cfg_attr(unix, ignore = "on Linux a file that cannot be read can still be kept")]
fn drops_databases_that_cannot_be_copied() {
    let engine = Engine::new();
    let database = engine
        .profile()
        .join("IndexedDB")
        .join("https_example.com_0.indexeddb.leveldb");
    // Everyone is denied reading the file and linking to it, but not deleting it.
    let output = process::Command::new("icacls")
        .arg(database.join("CURRENT"))
        .args(["/deny", "*S-1-1-0:(RD,WA)"])
        .output()
        .unwrap();
    assert!(output.status.success());

    let report = engine.prune();
    assert_eq!(report.kept_databases, 0);
    assert_eq!(report.dropped, ["IndexedDB"]);
    assert_eq!(report.kept_cookies, 2);
    assert!(!engine.profile().join("IndexedDB").exists());
    engine.assert_clean();
}

#[test]
fn drops_unreadable_data() {
    let engine = Engine::new();
    let cookies = engine.profile().join("Network").join("Cookies");
    let only = |kind: &str| {
        let mut report = everything();
        match kind {
            "cookies" => report.kept_cookies = 0,
            _ => report.kept_storage_keys = 0,
        }
        report.dropped.push(kind.to_owned());
        report
    };

    for change in [
        "ALTER TABLE cookies ADD COLUMN new_column TEXT",
        "UPDATE meta SET value = '25' WHERE key = 'version'",
        "DROP TABLE cookies",
    ] {
        let db = Connection::open(&cookies).unwrap();
        db.execute_batch(change).unwrap();
        drop(db);
        assert_eq!(engine.prune(), only("cookies"), "{change}");
        engine.assert_clean();
        fill(&engine.dir);
    }

    fs::write(&cookies, "not a database").unwrap();
    assert_eq!(engine.prune(), only("cookies"));
    fill(&engine.dir);

    fs::write(engine.dir.join("EBWebView").join("Local State"), "{").unwrap();
    assert_eq!(engine.prune(), only("cookies"));
    fill(&engine.dir);

    fs::remove_file(storage(&engine.dir).join("CURRENT")).unwrap();
    assert_eq!(engine.prune(), only("local storage"));
    fill(&engine.dir);

    let mut entries = storage_entries();
    entries[0].1 = b"2".to_vec();
    fs::remove_dir_all(storage(&engine.dir)).unwrap();
    leveldb::create(&storage(&engine.dir), &entries).unwrap();
    assert_eq!(engine.prune(), only("local storage"));
    engine.assert_clean();
}
