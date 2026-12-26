//! Files made to harm, with the sums made right so that what is damaged is really read.

use std::{
    collections::HashSet,
    fs,
    ops::Deref,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use rusqlite::Connection;

use super::*;

pub struct Dice(pub u64);
impl Dice {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit.max(1) as u64) as usize
    }
}

/// Number of tries: the usual one, or all of them, for some minutes, when `ALL_TURNS` is there.
pub fn turns(usual: usize, all: usize) -> usize {
    std::env::var_os("ALL_TURNS").map_or(usual, |_| all)
}

/// A folder for one test, erased at its end even when it fails.
pub struct Folder(PathBuf);

impl Deref for Folder {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn folder(name: &str) -> Folder {
    let folder = std::env::temp_dir().join(format!("casseur-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    Folder(folder)
}

#[test]
fn a_test_that_fails_leaves_nothing() {
    let kept = std::sync::Mutex::new(PathBuf::new());
    let failed = std::panic::catch_unwind(|| {
        let folder = folder("fails");
        fs::write(folder.join("file"), "text").unwrap();
        *kept.lock().unwrap() = folder.to_path_buf();
        assert!(!folder.exists(), "on purpose");
    });
    let folder = kept.into_inner().unwrap();
    assert!(failed.is_err() && folder.is_absolute() && !folder.exists());
}

/// Kinds of files that the author does not try: spare bytes, vacuum, log used several times, big ends.
#[test]
fn differential() {
    let folder = folder("diff");
    let mut dice = Dice(0x51ed_2701_89ab_cdef);
    let (mut same, mut lines_seen) = (0, 0);
    let rounds = turns(12, 60);
    for round in 0..rounds {
        // The same file each time: together they would take more than a gigabyte.
        for end in ["", "-wal", "-shm", "-journal"] {
            let _ = fs::remove_file(folder.join(format!("d{end}")));
        }
        let path = folder.join("d");
        assert!(!path.exists());
        let db = Connection::open(&path).unwrap();
        let page = [512, 1024, 2048, 4096, 8192, 65536][round % 6];
        db.pragma_update(None, "page_size", page).unwrap();
        db.pragma_update(None, "auto_vacuum", dice.below(3) as i64)
            .unwrap();
        let wal = round / 6 % 2 == 0;
        db.pragma_update(
            None,
            "journal_mode",
            if wal {
                "wal"
            } else {
                ["persist", "truncate", "delete"][dice.below(3)]
            },
        )
        .unwrap();
        db.pragma_update(None, "secure_delete", dice.below(2) as i64)
            .unwrap();
        if wal {
            db.pragma_update(None, "wal_autocheckpoint", [0, 3, 1000][dice.below(3)])
                .unwrap();
        }
        db.execute_batch("CREATE TABLE z(q); CREATE TABLE t(id INTEGER PRIMARY KEY, a, b, c); CREATE INDEX i ON t(b);").unwrap();
        for step in 0..6 {
            db.execute_batch("BEGIN").unwrap();
            for _ in 0..dice.below(300) {
                let id = dice.next() as i64 >> dice.below(64);
                let size = [
                    0,
                    1,
                    100,
                    page as usize - 40,
                    page as usize,
                    5 * page as usize,
                ][dice.below(6)];
                let text = "é".repeat(size / 2);
                db.execute(
                    "INSERT OR REPLACE INTO t (id, a, b, c) VALUES (?1, ?2, zeroblob(?3), ?4)",
                    (id, text, dice.below(size + 1) as i64, dice.next() as i64),
                )
                .unwrap();
            }
            if dice.below(3) == 0 {
                db.execute("DELETE FROM t WHERE abs(c) % 3 = 0", [])
                    .unwrap();
            }
            db.execute_batch("COMMIT").unwrap();
            if step == 3 && dice.below(2) == 0 {
                db.execute_batch("ALTER TABLE t ADD COLUMN late TEXT DEFAULT 'x';")
                    .unwrap();
            }
            if wal && dice.below(3) == 0 {
                let _: i64 = db
                    .query_row(
                        [
                            "PRAGMA wal_checkpoint(RESTART)",
                            "PRAGMA wal_checkpoint(TRUNCATE)",
                            "PRAGMA wal_checkpoint(PASSIVE)",
                        ][dice.below(3)],
                        [],
                        |r| r.get(0),
                    )
                    .unwrap();
            }
            if dice.below(6) == 0 {
                db.execute_batch("VACUUM; PRAGMA incremental_vacuum(5);")
                    .unwrap();
            }
            let copy = folder.join("copy");
            for end in ["", "-wal", "-journal"] {
                let to = folder.join(format!("copy{end}"));
                let _ = fs::remove_file(&to);
                let _ = fs::copy(folder.join(format!("d{end}")), to);
            }
            let mut request = db.prepare("SELECT id, a, length(b), c FROM t").unwrap();
            let expected: Vec<(i64, String, i64, i64)> = request
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            let ours: Vec<(i64, String, i64, i64)> = Database::open(&copy)
                .unwrap()
                .lines("t", ["id", "a", "b", "c"])
                .unwrap()
                .map(|line| {
                    let [id, a, b, c] = line.unwrap();
                    let Value::Blob(b) = b else { panic!("{b:?}") };
                    (
                        id.integer().unwrap(),
                        a.text().unwrap().to_owned(),
                        b.len() as i64,
                        c.integer().unwrap(),
                    )
                })
                .collect();
            assert!(
                ours == expected,
                "round {round} step {step} page {page} wal {wal}: {} {}",
                ours.len(),
                expected.len()
            );
            same += 1;
            lines_seen += ours.len();
        }
    }
    assert_eq!(same, 6 * rounds);
    assert!(lines_seen > 1000 * rounds, "{lines_seen}");
}

fn sums(content: &mut [u8], page: usize) {
    // Makes the sums of a log right again.
    let big = content[3] & 1 == 1;
    let mut s = [0u32; 2];
    let add = |bytes: &[u8], s: &mut [u32; 2]| {
        for p in bytes.as_chunks::<8>().0 {
            let w = |at: usize| {
                let w: [u8; 4] = p[at..at + 4].try_into().unwrap();
                if big {
                    u32::from_be_bytes(w)
                } else {
                    u32::from_le_bytes(w)
                }
            };
            s[0] = s[0].wrapping_add(w(0)).wrapping_add(s[1]);
            s[1] = s[1].wrapping_add(w(4)).wrapping_add(s[0]);
        }
    };
    add(&content[..24], &mut s);
    content[24..28].copy_from_slice(&s[0].to_be_bytes());
    content[28..32].copy_from_slice(&s[1].to_be_bytes());
    let salt: [u8; 8] = content[16..24].try_into().unwrap();
    let mut at = 32;
    while at + 24 + page <= content.len() {
        content[at + 8..at + 16].copy_from_slice(&salt);
        let (a, b) = (content[at..at + 8].to_vec(), at + 24);
        add(&a, &mut s);
        let body = content[b..b + page].to_vec();
        add(&body, &mut s);
        content[at + 16..at + 20].copy_from_slice(&s[0].to_be_bytes());
        content[at + 20..at + 24].copy_from_slice(&s[1].to_be_bytes());
        at = b + page;
    }
}

/// Changes where the pages say that things are, with values that exist elsewhere in the file.
pub fn hurt(content: &mut [u8], page: usize, first: usize, stride: usize, dice: &mut Dice) {
    let count = (content.len() - first) / stride;
    if count == 0 {
        return;
    }
    let base = first + dice.below(count) * stride;
    let number = |dice: &mut Dice| {
        [0, 1, 2, dice.below(count + 2) as u32, u32::MAX, 0x7fff_ffff][dice.below(6)]
    };
    let end = (base + page).min(content.len());
    let header = base + if dice.below(4) == 0 { 100 } else { 0 };
    let mut put = |at: usize, bytes: &[u8]| {
        if at + bytes.len() <= end {
            content[at..at + bytes.len()].copy_from_slice(bytes)
        }
    };
    match dice.below(9) {
        0 => put(header, &[[5, 0x0d, 2, 0x0a, 0][dice.below(5)]]),
        1 => put(header + 3, &(dice.next() as u16).to_be_bytes()),
        2 => {
            let n = number(dice);
            put(header + 8, &n.to_be_bytes())
        }
        3 => {
            let at = header + 8 + 2 * dice.below(page / 4);
            put(at, &((dice.next() % page as u64) as u16).to_be_bytes())
        }
        4 => {
            let n = number(dice);
            put(base, &n.to_be_bytes())
        }
        5 => {
            let at = base + dice.below(page);
            put(at, &[0xff; 9][..1 + dice.below(9)])
        }
        6 => {
            let at = base + dice.below(page);
            let n = number(dice);
            put(at, &n.to_be_bytes())
        }
        7 => {
            let at = base + dice.below(page);
            put(
                at,
                &[0x81, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0][dice.below(4)..],
            )
        }
        _ => {
            let at = base + dice.below(page);
            put(at, &[dice.next() as u8])
        }
    }
}

#[test]
fn hostile_pages() {
    let folder = folder("hostile");
    let mut dice = Dice(0x0dd_ba11_c0de_0001);
    let turns = turns(300, 4000);
    let (mut opened, mut read, mut slowest, mut largest) = (0, 0, Duration::ZERO, 0f64);
    for (page, wal) in [
        (512, false),
        (512, true),
        (1024, true),
        (4096, false),
        (65536, true),
    ] {
        let path = folder.join("base");
        for end in ["", "-wal", "-journal"] {
            let _ = fs::remove_file(folder.join(format!("base{end}")));
        }
        let db = Connection::open(&path).unwrap();
        db.pragma_update(None, "page_size", page as i64).unwrap();
        db.pragma_update(None, "journal_mode", if wal { "wal" } else { "delete" })
            .unwrap();
        db.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
        db.execute_batch("CREATE TABLE t(id INTEGER PRIMARY KEY, a, b); BEGIN;")
            .unwrap();
        for n in 0..400i64 {
            db.execute(
                "INSERT INTO t VALUES (?1, ?2, zeroblob(?3))",
                (
                    n * 7919,
                    "x".repeat(dice.below(200)),
                    if n % 20 == 0 { 3 * page as i64 } else { 5 },
                ),
            )
            .unwrap();
        }
        db.execute_batch("COMMIT").unwrap();
        let main = fs::read(&path).unwrap();
        let log = fs::read(folder.join("base-wal")).ok();
        // The largest pages make files of several megabytes.
        let turns = if page == 65536 { turns / 10 } else { turns };
        for _ in 0..turns {
            let (mut m, mut l) = (main.clone(), log.clone());
            for _ in 0..1 + dice.below(4) {
                match &mut l {
                    Some(l) => {
                        hurt(l, page, 56, page + 24, &mut dice);
                        if dice.below(8) == 0 {
                            let at = 32 + dice.below((l.len() - 32) / (page + 24)) * (page + 24);
                            let n = [0u32, 1, u32::MAX, 3][dice.below(4)];
                            l[at..at + 4].copy_from_slice(&n.to_be_bytes());
                            if dice.below(2) == 0 {
                                l[at + 4..at + 8].copy_from_slice(&u32::MAX.to_be_bytes());
                            }
                        }
                    }
                    None => hurt(&mut m, page, 0, page, &mut dice),
                }
            }
            if let Some(l) = &mut l {
                sums(l, page);
                fs::write(folder.join("h-wal"), &l).unwrap();
            } else {
                let _ = fs::remove_file(folder.join("h-wal"));
            }
            fs::write(folder.join("h"), &m).unwrap();
            let whole = m.len() + l.as_ref().map_or(0, Vec::len);
            let start = Instant::now();
            let mut bytes = 0;
            if let Ok(db) = Database::open(&folder.join("h")) {
                opened += 1;
                if let Ok(lines) = db.lines("t", ["id", "a", "b"]) {
                    let mut numbers = HashSet::new();
                    for line in lines.map_while(Result::ok) {
                        read += 1;
                        assert!(numbers.insert(line[0].integer()));
                        bytes += line
                            .iter()
                            .map(|v| match v {
                                Value::Text(b) | Value::Blob(b) => b.len(),
                                _ => 8,
                            })
                            .sum::<usize>();
                    }
                }
            }
            slowest = slowest.max(start.elapsed());
            largest = largest.max(bytes as f64 / whole as f64);
        }
    }
    println!(
        "{opened} opened, {read} lines, slowest {slowest:?}, at most {largest:.2} times the files"
    );
    assert!(opened > 2 * turns && read > 100 * turns, "{opened} {read}");
    assert!(largest < 1.5 && slowest < Duration::from_secs(5));
}

/// The text of a missing column is given again for every line: a long one is refused.
#[test]
fn defaults_multiply() {
    let folder = folder("defaults");
    let path = folder.join("d");
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE t(id INTEGER PRIMARY KEY); BEGIN;")
        .unwrap();
    for n in 0..1000 {
        db.execute("INSERT INTO t VALUES (?1)", [n]).unwrap();
    }
    db.execute_batch(&format!(
        "COMMIT; ALTER TABLE t ADD COLUMN a TEXT DEFAULT '{}';",
        "x".repeat(400_000)
    ))
    .unwrap();
    drop(db);
    assert!(Database::open(&path).unwrap().lines("t", ["a"]).is_err());
}

#[test]
fn a_huge_request_text() {
    let columns =
        |count: usize| schema::columns(&format!("CREATE TABLE t(a{})", ",a".repeat(count - 1)));
    assert!(columns(10_000_000).is_err());
    assert!(columns(2001).is_err());
    assert_eq!(columns(2000).unwrap().len(), 2000);
    let long = |size| schema::columns(&format!("CREATE TABLE t(a /*{}*/)", " ".repeat(size)));
    assert!(long(1_000_000).is_err());
    assert_eq!(long(900_000).unwrap().len(), 1);

    // In a file, where the text is not even read.
    let folder = folder("sql");
    let path = folder.join("s");
    let db = Connection::open(&path).unwrap();
    let sql = format!("CREATE TABLE t(a /*{}*/)", " ".repeat(3_000_000));
    db.execute_batch(&sql).unwrap();
    drop(db);
    assert!(Database::open(&path).is_err());
}

/// Journal of many small groups: each one is read far ahead.
#[test]
fn a_journal_of_small_groups() {
    let folder = folder("groups");
    let path = folder.join("g");
    let db = Connection::open(&path).unwrap();
    db.execute_batch("PRAGMA page_size=512; CREATE TABLE t(a);")
        .unwrap();
    drop(db);
    let main = fs::read(&path).unwrap();
    let mut group = vec![0u8; 1536];
    group[..8].copy_from_slice(&[0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7]);
    for (at, value) in [
        (8, 1u32),
        (12, 0),
        (16, main.len() as u32 / 512),
        (20, 512),
        (24, 512),
    ] {
        group[at..at + 4].copy_from_slice(&value.to_be_bytes());
    }
    group[512..516].copy_from_slice(&1u32.to_be_bytes());
    group[516..1028].copy_from_slice(&main[..512]);
    let sum = u32::from(main[312]) + u32::from(main[112]);
    group[1028..1032].copy_from_slice(&sum.to_be_bytes());
    let journal = group.repeat(65_536);
    fs::write(folder.join("g-journal"), &journal).unwrap();
    let start = Instant::now();
    assert!(Database::open(&path).is_ok());
    assert!(
        start.elapsed() < Duration::from_secs(20),
        "{:?}",
        start.elapsed()
    );
}

/// The journal names a file: SQLite looks whether it exists, Brume never does. On Windows, looking for this one
/// would give the password of the session to a stranger.
#[test]
fn a_journal_names_a_file_elsewhere() {
    let folder = folder("group");
    let path = folder.join("n");
    let db = Connection::open(&path).unwrap();
    db.execute_batch("PRAGMA page_size=512; CREATE TABLE t(a); INSERT INTO t VALUES (1)")
        .unwrap();
    drop(db);
    let count = fs::metadata(&path).unwrap().len() as u32 / 512;
    let here = folder.join("n-mj0123").to_str().unwrap().to_owned();
    fs::write(&here, "").unwrap();
    for name in [
        "//attaquant.invalid/partage/x",
        r"\\attaquant.invalid\partage\x",
        "n-mj4567",
        &here,
    ] {
        for is_started in [false, true] {
            let mut journal = vec![0u8; 512];
            if is_started {
                journal[..8].copy_from_slice(&[0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7]);
                for (at, value) in [(16, count), (20, 512), (24, 512)] {
                    journal[at..at + 4].copy_from_slice(&value.to_be_bytes());
                }
            }
            journal.extend(name.as_bytes());
            journal.extend((name.len() as u32).to_be_bytes());
            journal.extend(name.bytes().map(u32::from).sum::<u32>().to_be_bytes());
            journal.extend([0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7]);
            fs::write(folder.join("n-journal"), journal).unwrap();
            // The answer is the same for a file that exists and for one that does not. A journal that was
            // finished starts with zeros, and keeps its end.
            assert_eq!(Database::open(&path).is_err(), is_started, "{name}");
        }
    }
}
