//! Cookies, and the key that decrypts them.

use std::error::Error;
use std::fs;
use std::io;
use std::path::Path;

use serde_json::json;

use super::allowed::AllowedSites;
use super::write_synced;
use crate::storage::sqlite::{Database, Index, NewTable, Value, build};

/// The columns of schema version 24, with the two that Edge adds.
const COLUMNS: [(&str, &str); 22] = [
    ("creation_utc", "INTEGER NOT NULL"),
    ("host_key", "TEXT NOT NULL"),
    ("top_frame_site_key", "TEXT NOT NULL"),
    ("name", "TEXT NOT NULL"),
    ("value", "TEXT NOT NULL"),
    ("encrypted_value", "BLOB NOT NULL"),
    ("path", "TEXT NOT NULL"),
    ("expires_utc", "INTEGER NOT NULL"),
    ("is_secure", "INTEGER NOT NULL"),
    ("is_httponly", "INTEGER NOT NULL"),
    ("last_access_utc", "INTEGER NOT NULL"),
    ("has_expires", "INTEGER NOT NULL"),
    ("is_persistent", "INTEGER NOT NULL"),
    ("priority", "INTEGER NOT NULL"),
    ("samesite", "INTEGER NOT NULL"),
    ("source_scheme", "INTEGER NOT NULL"),
    ("source_port", "INTEGER NOT NULL"),
    ("last_update_utc", "INTEGER NOT NULL"),
    ("source_type", "INTEGER NOT NULL"),
    ("has_cross_site_ancestor", "INTEGER NOT NULL"),
    ("is_edgelegacycookie", "INTEGER DEFAULT 0"),
    ("browser_provenance", "INTEGER DEFAULT 0"),
];

/// Places of the host and of the site of the tab.
const HOST: usize = 1;
const TOP_SITE: usize = 2;
/// Columns that tell a cookie from another: the host, the site of the tab, `has_cross_site_ancestor`, the
/// name, the path, the scheme and the port.
const KEY: [usize; 7] = [1, 2, 19, 3, 6, 15, 16];

/// The versions that go with these columns. A database with other versions is not kept.
const VERSIONS: [(&str, &str); 4] = [
    ("version", "24"),
    ("last_compatible_version", "24"),
    ("edge_version_number", "3"),
    ("compatible_edge_version_number", "3"),
];

/// Returns the number of cookies kept, or `None` if the data is unreadable. `from` and `to` hold the
/// profile folders.
pub fn copy(
    from: &Path,
    to: &Path,
    profile_folder: &str,
    allowed: &AllowedSites,
) -> io::Result<Option<usize>> {
    let folder = Path::new(profile_folder).join("Network");
    let source = from.join(&folder).join("Cookies");
    if !source.try_exists()? {
        return Ok(Some(0));
    }
    let (Ok(key), Ok(rows)) = (read_key(from), allowed_rows(&source, allowed)) else {
        return Ok(None);
    };
    let kept = rows.len();
    if kept > 0 {
        let target = to.join(&folder);
        fs::create_dir_all(&target)?;
        write_synced(&to.join("Local State"), key.as_bytes())?;
        write_synced(&target.join("Cookies"), &new_database(rows)?)?;
    }
    Ok(Some(kept))
}

/// The content of a `Local State` file that only holds the cookie key.
fn read_key(dir: &Path) -> Result<String, Box<dyn Error>> {
    let state: serde_json::Value = serde_json::from_slice(&fs::read(dir.join("Local State"))?)?;
    let key = state.get("os_crypt").ok_or("no cookie key")?;
    Ok(json!({ "os_crypt": key }).to_string())
}

/// Any doubt on a line is a doubt on the whole file.
fn allowed_rows(
    database: &Path,
    allowed: &AllowedSites,
) -> Result<Vec<Vec<Value>>, Box<dyn Error>> {
    let database = Database::open(database)?;
    let versions = database
        .lines("meta", ["key", "value"])?
        .collect::<io::Result<Vec<_>>>()?;
    for (key, expected) in VERSIONS {
        let mut versions = versions.iter();
        let version = versions.find(|[name, _]| name.text() == Some(key));
        if version.and_then(|[_, version]| version.text()) != Some(expected) {
            return Err(format!("unknown {key}").into());
        }
    }
    if !database
        .columns("cookies")?
        .iter()
        .eq(COLUMNS.iter().map(|(name, _)| name))
    {
        return Err("unknown columns".into());
    }

    let mut kept = Vec::new();
    for row in database.lines("cookies", COLUMNS.map(|(name, _)| name))? {
        let row = row?;
        if !row
            .iter()
            .zip(COLUMNS)
            .all(|(value, (_, kind))| fits(value, kind))
        {
            return Err("unexpected value".into());
        }
        let (Some(host), Some(top_site)) = (row[HOST].text(), row[TOP_SITE].text()) else {
            continue;
        };
        if allowed.has_host(host.strip_prefix('.').unwrap_or(host))
            && (top_site.is_empty() || allowed.has_origin(top_site))
        {
            kept.push(row.into());
        }
    }
    Ok(kept)
}

fn fits(value: &Value, kind: &str) -> bool {
    match value {
        Value::Null => !kind.contains("NOT NULL"),
        Value::Integer(_) => kind.starts_with("INTEGER"),
        Value::Real(_) => false,
        Value::Text(_) => kind.starts_with("TEXT"),
        Value::Blob(_) => kind.starts_with("BLOB"),
    }
}

/// The rows go to a new database: deleted ones would stay in the free pages of the old one. A damaged source
/// can hold duplicates, which are left out.
fn new_database(rows: Vec<Vec<Value>>) -> io::Result<Vec<u8>> {
    let definitions: Vec<String> = COLUMNS
        .iter()
        .map(|(name, kind)| format!("{name} {kind}"))
        .collect();
    let sql = format!("CREATE TABLE cookies({})", definitions.join(", "));
    let names = KEY.map(|column| COLUMNS[column].0).join(", ");
    let index = format!("CREATE UNIQUE INDEX cookies_unique_index ON cookies({names})");
    let versions = VERSIONS.map(|(key, value)| vec![key.into(), value.into()]);
    build(vec![
        NewTable {
            name: "meta",
            sql: "CREATE TABLE meta(key LONGVARCHAR NOT NULL UNIQUE PRIMARY KEY, value LONGVARCHAR)",
            lines: versions.into(),
            index: Index {
                name: "sqlite_autoindex_meta_1",
                sql: None,
                columns: &[0],
            },
        },
        NewTable {
            name: "cookies",
            sql: &sql,
            lines: rows,
            index: Index {
                name: "cookies_unique_index",
                sql: Some(&index),
                columns: &KEY,
            },
        },
    ])
}

#[cfg(test)]
mod attack {
    use rusqlite::Connection;

    use super::*;
    use crate::storage::sqlite::attack::{Dice, folder, hurt, turns};

    /// Whatever the old file holds, the new one is sound for the real SQLite, and holds no cookie of another site.
    #[test]
    fn hostile_cookies() {
        let top = folder("cookies");
        let (from, to) = (top.join("from"), top.join("to"));
        let network = from.join("p").join("Network");
        fs::create_dir_all(&network).unwrap();
        fs::write(from.join("Local State"), br#"{"os_crypt":{"k":1}}"#).unwrap();
        let path = network.join("Cookies");
        let db = Connection::open(&path).unwrap();
        let definitions: Vec<String> = COLUMNS
            .iter()
            .map(|(name, kind)| format!("{name} {kind}"))
            .collect();
        db.execute_batch(&format!("PRAGMA page_size=1024; CREATE TABLE meta(key LONGVARCHAR NOT NULL UNIQUE PRIMARY KEY, value LONGVARCHAR); CREATE TABLE cookies({}); BEGIN;", definitions.join(", "))).unwrap();
        for (key, value) in VERSIONS {
            db.execute("INSERT INTO meta VALUES (?1, ?2)", (key, value))
                .unwrap();
        }
        for n in 0..300 {
            let host = if n % 3 == 0 {
                "bad.example"
            } else {
                ".good.example"
            };
            db.execute("INSERT INTO cookies VALUES (?1, ?2, '', ?3, ?4, zeroblob(?5), '/', 2, 1, 1, 1, 1, 1, 1, 1, 2, 443, 1, 1, 0, 0, 0)", (n, host, format!("name{}", n % 250), "v".repeat(n as usize % 90), if n % 40 == 0 { 3000 } else { 20 })).unwrap();
        }
        db.execute_batch("COMMIT").unwrap();
        drop(db);
        let sound = fs::read(&path).unwrap();
        let sites = ["good.example".to_owned()];
        let mut dice = Dice(0x00c0_0c1e_5bad_f00d);
        let (mut refused, mut made, mut kept) = (0, 0, 0);
        let turns = turns(1000, 6000);
        for _ in 0..turns {
            let mut bad = sound.clone();
            for _ in 0..dice.below(3) {
                hurt(&mut bad, 1024, 0, 1024, &mut dice);
            }
            fs::write(&path, &bad).unwrap();
            let target = to.join("p").join("Network").join("Cookies");
            let _ = fs::remove_file(&target);
            match copy(&from, &to, "p", &AllowedSites(&sites)).unwrap() {
                None => refused += 1,
                Some(0) => {}
                Some(count) => {
                    made += 1;
                    kept += count;
                    let db = Connection::open(&target).unwrap();
                    let check: String = db
                        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
                        .unwrap();
                    assert_eq!(check, "ok");
                    let others: i64 = db.query_row("SELECT count(*) FROM cookies WHERE host_key NOT IN ('.good.example', 'good.example')", [], |r| r.get(0)).unwrap();
                    if others != 0 {
                        let host: String = db.query_row("SELECT host_key FROM cookies WHERE host_key NOT IN ('.good.example', 'good.example')", [], |r| r.get(0)).unwrap();
                        assert!(
                            AllowedSites(&sites).has_host(host.trim_start_matches('.')),
                            "{host}"
                        );
                    }
                }
            }
        }
        assert!(
            refused > turns / 60 && made > turns / 6 && kept > 16 * turns,
            "{refused} {made} {kept}"
        );
    }
}
