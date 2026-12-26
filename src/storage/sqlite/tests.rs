//! Compares this code with the real SQLite, which only exists in the tests.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use rusqlite::{Connection, types};

use super::*;

/// The same numbers at each run, so that a failure can be seen again.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }

    fn bytes(&mut self, most: usize) -> Vec<u8> {
        let length = self.below(most + 1);
        (0..length).map(|_| self.next() as u8).collect()
    }

    fn value(&mut self) -> Value {
        let most = if self.below(8) == 0 { 9000 } else { 60 };
        match self.below(6) {
            0 => Value::Null,
            1 => Value::Integer(self.below(3) as i64),
            2 => Value::Integer((self.next() as i64) >> self.below(64)),
            3 => Value::Real(self.next() as i32 as f64 / 7.0),
            4 => Value::Blob(self.bytes(most)),
            _ => {
                let bytes = self.bytes(most / 2).into_iter();
                Value::Text(bytes.map(|byte| 32 + byte % 90).collect())
            }
        }
    }
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("brume-sqlite-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    /// Copies a database with its companions, as they are while its user still works.
    fn copy(&self, from: &str, to: &str) -> PathBuf {
        for end in ["", "-wal", "-journal"] {
            let (from, to) = (format!("{from}{end}"), format!("{to}{end}"));
            let _ = fs::remove_file(self.0.join(&to));
            let _ = fs::copy(self.0.join(from), self.0.join(to));
        }
        self.0.join(to)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

type Line = [Value; 4];

fn real(database: &Connection) -> Vec<Line> {
    let mut request = database.prepare("SELECT id, a, b, c FROM t").unwrap();
    let lines = request.query_map([], |line| {
        let value = |at| -> rusqlite::Result<Value> {
            Ok(match line.get_ref(at)? {
                types::ValueRef::Null => Value::Null,
                types::ValueRef::Integer(value) => Value::Integer(value),
                types::ValueRef::Real(value) => Value::Real(value),
                types::ValueRef::Text(value) => Value::Text(value.into()),
                types::ValueRef::Blob(value) => Value::Blob(value.into()),
            })
        };
        Ok([value(0)?, value(1)?, value(2)?, value(3)?])
    });
    lines.unwrap().map(Result::unwrap).collect()
}

fn ours(path: &Path) -> io::Result<Vec<Line>> {
    Database::open(path)?
        .lines("T", ["ID", "a", "b", "c"])?
        .collect()
}

fn to_real(value: &Value) -> types::Value {
    match value {
        Value::Null => types::Value::Null,
        Value::Integer(value) => types::Value::Integer(*value),
        Value::Real(value) => types::Value::Real(*value),
        Value::Text(value) => types::Value::Text(String::from_utf8(value.clone()).unwrap()),
        Value::Blob(value) => types::Value::Blob(value.clone()),
    }
}

/// Adds, changes and removes lines, as a browser does.
fn work(database: &Connection, dice: &mut Dice, times: usize) {
    for _ in 0..times {
        let id = dice.below(4000) as i64 - 50;
        let values = [dice.value(), dice.value(), dice.value()].map(|value| to_real(&value));
        let [a, b, c] = &values;
        match dice.below(5) {
            0 => database.execute("DELETE FROM t WHERE id = ?1", [id]),
            1 => database.execute("UPDATE t SET a = ?2, b = ?3 WHERE id = ?1", (id, a, b)),
            _ => database.execute(
                "INSERT OR REPLACE INTO t (id, a, b, c) VALUES (?1, ?2, ?3, ?4)",
                (id, a, b, c),
            ),
        }
        .unwrap();
    }
}

fn start(path: &Path, page: usize, mode: &str) -> Connection {
    let database = Connection::open(path).unwrap();
    database
        .pragma_update(None, "page_size", page as i64)
        .unwrap();
    database.pragma_update(None, "journal_mode", mode).unwrap();
    let sql = "CREATE TABLE other(x); CREATE TABLE t(id INTEGER PRIMARY KEY, a, b, c); CREATE INDEX i ON t(a, b);";
    database.execute_batch(sql).unwrap();
    database
}

#[test]
fn reads_what_sqlite_writes() {
    let folder = Folder::new("read");
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    for page in [512, 1024, 4096, 32768, 65536] {
        for mode in ["delete", "wal"] {
            let name = format!("{page}-{mode}");
            let database = start(&folder.0.join(&name), page, mode);
            for _ in 0..4 {
                let change = database.unchecked_transaction().unwrap();
                work(&change, &mut dice, 400);
                change.commit().unwrap();
                // With "wal", the last changes are only in the log.
                let copy = folder.copy(&name, "copy");
                assert_eq!(copy.with_file_name("copy-wal").exists(), mode == "wal");
                let expected = real(&database);
                assert!(expected.len() > 200);
                assert!(ours(&copy).unwrap() == expected, "{name}");
            }
        }
    }
}

/// The browser is killed in the middle of a change.
#[test]
fn an_unfinished_change_is_not_read() {
    let folder = Folder::new("unfinished");
    let mut dice = Dice(0x1234_5678_9abc_def1);
    for page in [512, 4096] {
        for mode in ["delete", "persist", "wal"] {
            let name = format!("{page}-{mode}");
            let database = start(&folder.0.join(&name), page, mode);
            // The pages of the change do not fit: they are written before the end.
            database.pragma_update(None, "cache_size", 5).unwrap();
            let mut needed = false;
            for turn in 0..4 {
                let change = database.unchecked_transaction().unwrap();
                work(&change, &mut dice, 300);
                change.commit().unwrap();
                let expected = real(&database);

                let change = database.unchecked_transaction().unwrap();
                work(&change, &mut dice, 200);
                let copy = folder.copy(&name, "copy");
                let companion = if mode == "wal" {
                    "copy-wal"
                } else {
                    "copy-journal"
                };
                let companion = copy.with_file_name(companion);
                assert!(companion.metadata().unwrap().len() > 0);
                let ours = ours(&copy).unwrap();
                assert!(ours == expected, "{name} {turn}");
                fs::remove_file(companion).unwrap();
                needed |= self::ours(&copy).map_or(true, |alone| alone != expected);
                change.rollback().unwrap();
            }
            // If the file alone was always enough, the test would prove nothing.
            assert!(needed, "{name}");
        }
    }
}

#[test]
fn understands_the_columns() {
    let folder = Folder::new("columns");
    let path = folder.0.join("base");
    let database = Connection::open(&path).unwrap();
    database
        .execute_batch(
            r#"CREATE TABLE "a ""b""" (-- comment, with (signs
               [first one] TEXT DEFAULT ('x, y'), /* , */ `primary` INTEGER, "id" INTEGER NOT NULL,
               price DECIMAL(10, 2) CHECK (price > 0), CONSTRAINT k PRIMARY KEY (id), UNIQUE (price, id));
             INSERT INTO "a ""b""" VALUES ('one', 2, 30, 4);
             ALTER TABLE "a ""b""" ADD COLUMN late INTEGER DEFAULT -5;
             ALTER TABLE "a ""b""" ADD COLUMN note VARCHAR(9) DEFAULT 'it''s';
             ALTER TABLE "a ""b""" ADD COLUMN zero TEXT DEFAULT 0;
             CREATE TABLE down(id INTEGER PRIMARY KEY DESC, x);
             INSERT INTO down VALUES (7, 8);
             CREATE TABLE no_number(a PRIMARY KEY) WITHOUT ROWID;
             CREATE TABLE computed(a, b AS (a + 1), c);
             CREATE VIEW seen AS SELECT 1 AS x;"#,
        )
        .unwrap();
    drop(database);
    let database = Database::open(&path).unwrap();
    let names = database.columns("A \"B\"").unwrap();
    let expected = [
        "first one",
        "primary",
        "id",
        "price",
        "late",
        "note",
        "zero",
    ];
    assert_eq!(names, expected);
    let mut lines = database
        .lines(
            "a \"b\"",
            ["late", "id", "first one", "note", "zero", "price"],
        )
        .unwrap();
    let expected = [
        Value::Integer(-5),
        Value::Integer(30),
        "one".into(),
        "it's".into(),
        "0".into(),
        Value::Integer(4),
    ];
    assert_eq!(lines.next().unwrap().unwrap(), expected);
    assert!(lines.next().is_none());
    let mut lines = database.lines("down", ["id"]).unwrap();
    assert_eq!(lines.next().unwrap().unwrap(), [Value::Integer(7)]);
    for table in ["no_number", "computed", "seen", "missing"] {
        assert!(database.lines(table, ["a"]).is_err(), "{table}");
    }
    assert!(database.lines("down", ["y"]).is_err());
}

#[test]
fn sqlite_reads_what_is_written() {
    let folder = Folder::new("write");
    let path = folder.0.join("made");
    let mut dice = Dice(0xfeed_beef_1234_5677);
    for count in [0, 1, 2, 3, 5, 17, 60, 61, 62, 400, 1111, 30_000] {
        let is_large = count > 5000;
        // The first value tells the lines apart. The two indexes start with others.
        let lines: Vec<Line> = (0..count)
            .map(|number| {
                let mut value = || match dice.value() {
                    // The order of whole numbers and of others together is not written here.
                    Value::Real(value) => Value::Integer(value as i64),
                    Value::Text(_) | Value::Blob(_) if is_large => {
                        Value::Integer(dice.next() as i64)
                    }
                    value => value,
                };
                [Value::Integer(number), value(), value(), value()]
            })
            .collect();
        let table = |name, sql, index| NewTable {
            name,
            sql,
            lines: lines.iter().cloned().map(Into::into).collect(),
            index,
        };
        let content = build(vec![
            table(
                "t",
                "CREATE TABLE t(id, a, b, c)",
                Index {
                    name: "i",
                    sql: Some("CREATE INDEX i ON t(a, id, c)"),
                    columns: &[1, 0, 3],
                },
            ),
            table(
                "u",
                "CREATE TABLE u(id, a, b, c)",
                Index {
                    name: "j",
                    sql: Some("CREATE INDEX j ON u(b, a, id)"),
                    columns: &[2, 1, 0],
                },
            ),
        ])
        .unwrap();
        fs::write(&path, content).unwrap();
        let database = Connection::open(&path).unwrap();
        let check: String = database
            .query_row("PRAGMA integrity_check", [], |line| line.get(0))
            .unwrap();
        assert_eq!(check, "ok", "{count} lines");
        assert!(real(&database) == lines && ours(&path).unwrap() == lines);
        // It can go on from there.
        database
            .pragma_update(None, "journal_mode", "delete")
            .unwrap();
        let sql = "INSERT INTO t VALUES (1, 'new', 3, 4); DELETE FROM u; VACUUM;";
        database.execute_batch(sql).unwrap();
        assert_eq!(real(&database).len(), lines.len() + 1);
        drop(database);
        fs::remove_file(&path).unwrap();
    }
}

#[test]
fn of_two_equal_lines_the_first_is_kept() {
    let folder = Folder::new("twice");
    let path = folder.0.join("made");
    let line = |key: &str, value: i64| vec![key.into(), Value::Integer(value)];
    let content = build(vec![NewTable {
        name: "t",
        sql: "CREATE TABLE t(a, b)",
        lines: vec![line("x", 1), line("y", 2), line("x", 3)],
        index: Index {
            name: "i",
            sql: Some("CREATE UNIQUE INDEX i ON t(a)"),
            columns: &[0],
        },
    }]);
    fs::write(&path, content.unwrap()).unwrap();
    let database = Database::open(&path).unwrap();
    let lines = database.lines("t", ["a", "b"]).unwrap();
    let lines: Vec<_> = lines.map(Result::unwrap).collect();
    let expected = [("x", 1), ("y", 2)].map(|(a, b)| [a.into(), Value::Integer(b)]);
    assert_eq!(lines, expected);
}

/// Files made to harm: whatever they hold, reading ends, soon, and with no more memory than the file.
#[test]
fn a_damaged_file_does_no_harm() {
    let folder = Folder::new("damaged");
    let mut dice = Dice(0x0bad_cafe_dead_4321);
    let patient = Duration::from_secs(5);
    for (page, mode) in [
        (512, "wal"),
        (512, "delete"),
        (4096, "wal"),
        (4096, "delete"),
    ] {
        let name = format!("{page}-{mode}");
        let database = start(&folder.0.join(&name), page, mode);
        database.pragma_update(None, "cache_size", 5).unwrap();
        work(&database, &mut dice, 150);
        let change = database.unchecked_transaction().unwrap();
        work(&change, &mut dice, 150);
        let copy = folder.copy(&name, "copy");
        let ends = ["", "-wal", "-journal"];
        let paths = ends.map(|end| copy.with_file_name(format!("copy{end}")));
        let sound = paths.each_ref().map(|path| fs::read(path).ok());
        let whole: usize = sound.iter().flatten().map(Vec::len).sum();
        let mut read = 0;
        for _ in 0..600 {
            for (path, sound) in paths.iter().zip(&sound) {
                let Some(sound) = sound else { continue };
                let mut content = sound.clone();
                for _ in 0..dice.below(6) {
                    // The start of the pages says where everything is.
                    let page_start = dice.below(content.len().div_ceil(page)) * page;
                    let at = match dice.below(3) {
                        0 => dice.below(content.len()),
                        1 => dice.below(100.min(content.len())),
                        _ => (page_start + dice.below(24)).min(content.len() - 1),
                    };
                    content[at] = [0, 1, 0x7f, 0xff, dice.next() as u8][dice.below(5)];
                }
                if dice.below(10) == 0 {
                    content.truncate(dice.below(content.len()));
                }
                fs::write(path, content).unwrap();
            }
            let start = Instant::now();
            if let Ok(database) = Database::open(&copy)
                && let Ok(lines) = database.lines("t", ["id", "a", "b", "c"])
            {
                let sizes = lines.map_while(Result::ok).map(|line| {
                    read += 1;
                    let size = |value: &Value| match value {
                        Value::Text(bytes) | Value::Blob(bytes) => bytes.len(),
                        _ => 0,
                    };
                    line.iter().map(size).sum::<usize>()
                });
                assert!(sizes.sum::<usize>() <= whole);
            }
            assert!(start.elapsed() < patient);
        }
        assert!(read > 1000, "{name}: only {read} lines");
        drop(change);
    }
}

/// Reading ahead after each header would take minutes on a large file.
#[test]
fn a_journal_made_of_headers_ends_soon() {
    let folder = Folder::new("headers");
    let path = folder.0.join("base");
    drop(start(&path, 512, "delete"));
    let expected = ours(&path).unwrap();
    let mut header = vec![0; 512];
    header[..8].copy_from_slice(&[0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7]);
    let pages = fs::metadata(&path).unwrap().len() / 512;
    for (at, value) in [(16, pages as u32), (20, 512), (24, 512)] {
        header[at..at + 4].copy_from_slice(&value.to_be_bytes());
    }
    fs::write(folder.0.join("base-journal"), header.repeat(100_000)).unwrap();
    let start = Instant::now();
    assert!(ours(&path).unwrap() == expected);
    assert!(start.elapsed() < Duration::from_secs(3));
}
