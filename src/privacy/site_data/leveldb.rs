//! Reads a whole LevelDB database, and creates a new one.
//!
//! The library works on files held in memory: opening a database modifies its files, and the ones
//! being read must stay as they are until the new folder is complete.

use std::error::Error;
use std::fs;
use std::io::{self, Read, Write};
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::rc::Rc;

use rusty_leveldb::{CompressorId, DB, LdbIterator, MemEnv, Options, compressor};

use super::write_synced;

pub type Entry = (Vec<u8>, Vec<u8>);

/// The library also looks for this path on the disk, so it must not be a valid one.
const IN_MEMORY: &str = "<memory>";

const FOOTER_LEN: usize = 48;
const FOOTER_MAGIC: [u8; 8] = 0xdb47_7524_8b80_fb57_u64.to_le_bytes();
/// Compression type and checksum.
const BLOCK_TRAILER_LEN: u64 = 5;

/// A damaged record or block is left out without an error.
pub fn read(dir: &Path) -> Result<Vec<Entry>, Box<dyn Error>> {
    let options = Options {
        create_if_missing: false,
        ..in_memory()
    };
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str().filter(|name| is_database_file(name)) else {
            continue;
        };
        if !entry.file_type()?.is_file() {
            continue;
        }
        let content = fs::read(entry.path())?;
        // A crash can leave an incomplete table that is not in use. If this one is in use, opening
        // the database fails because it is missing.
        if name.ends_with(".ldb") && !has_valid_footer(&content) {
            continue;
        }
        options
            .env
            .open_writable_file(&Path::new(IN_MEMORY).join(name))?
            .write_all(&content)?;
    }

    // The library panics on some corrupt files. This needs the default `panic = "unwind"` profile.
    panic::catch_unwind(AssertUnwindSafe(|| {
        let mut db = DB::open(IN_MEMORY, options)?;
        let mut iterator = db.new_iter()?;
        let mut entries = Vec::new();
        while let Some((key, value)) = iterator.next() {
            entries.push((key.to_vec(), value.to_vec()));
        }
        Ok(entries)
    }))
    .map_err(|_| "corrupt database")?
}

pub fn create(dir: &Path, entries: &[Entry]) -> io::Result<()> {
    let options = in_memory();
    let env = options.env.clone();
    let mut db = DB::open(IN_MEMORY, options).map_err(io::Error::other)?;
    for (key, value) in entries {
        db.put(key, value).map_err(io::Error::other)?;
    }
    db.close().map_err(io::Error::other)?;

    fs::create_dir_all(dir)?;
    let memory = Path::new(IN_MEMORY);
    for name in env.children(memory).map_err(io::Error::other)? {
        if !name.to_str().is_some_and(is_database_file) {
            continue;
        }
        let mut content = Vec::new();
        env.open_sequential_file(&memory.join(&name))
            .map_err(io::Error::other)?
            .read_to_end(&mut content)?;
        write_synced(&dir.join(&name), &content)?;
    }
    Ok(())
}

fn in_memory() -> Options {
    Options {
        env: Rc::new(Box::new(MemEnv::new())),
        compressor: compressor::NoneCompressor::ID,
        ..Options::default()
    }
}

/// Leaves out the lock and the text logs.
fn is_database_file(name: &str) -> bool {
    name == "CURRENT"
        || name.starts_with("MANIFEST-")
        || name.ends_with(".log")
        || name.ends_with(".ldb")
}

/// The library allocates the sizes found in the footer, which has no checksum, without comparing
/// them to the size of the file. A huge one would abort the program.
fn has_valid_footer(table: &[u8]) -> bool {
    let Some((blocks, footer)) = table.split_last_chunk::<FOOTER_LEN>() else {
        return false;
    };
    let Some(mut handles) = footer.strip_suffix(&FOOTER_MAGIC) else {
        return false;
    };
    (0..2).all(|_| {
        let (Some(offset), Some(size)) = (read_varint(&mut handles), read_varint(&mut handles))
        else {
            return false;
        };
        offset
            .checked_add(size)
            .and_then(|end| end.checked_add(BLOCK_TRAILER_LEN))
            .is_some_and(|end| end <= blocks.len() as u64)
    })
}

fn read_varint(bytes: &mut &[u8]) -> Option<u64> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        value |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some(value);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::{env, process};

    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            Folder(env::temp_dir().join(format!("brume-leveldb-{name}-{}", process::id())))
        }

        fn files(&self) -> Vec<PathBuf> {
            fs::read_dir(&self.0)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect()
        }

        fn table(&self) -> PathBuf {
            let is_table = |file: &PathBuf| file.extension().is_some_and(|ext| ext == "ldb");
            self.files().into_iter().find(is_table).unwrap()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn entries(count: u8, size: usize) -> Vec<Entry> {
        (0..count).map(|i| (vec![i; 20], vec![i; size])).collect()
    }

    #[test]
    fn reads_what_it_creates() {
        let folder = Folder::new("large");
        // Enough for tables and logs, with values that span several blocks.
        let large = entries(6, 1_500_000);
        create(&folder.0, &large).unwrap();
        assert!(folder.table().exists());
        assert!(read(&folder.0).unwrap() == large);
    }

    #[test]
    fn survives_damaged_files() {
        let folder = Folder::new("damaged");
        let small = entries(10, 30);
        create(&folder.0, &small).unwrap();
        for file in folder.files() {
            let content = fs::read(&file).unwrap();
            for i in 0..content.len() {
                let mut damaged = content.clone();
                damaged[i] ^= 0x55;
                fs::write(&file, &damaged).unwrap();
                if let Ok(found) = read(&folder.0) {
                    assert!(found.iter().all(|entry| small.contains(entry)));
                }
                fs::write(&file, &content[..i]).unwrap();
                if let Ok(found) = read(&folder.0) {
                    assert!(found.iter().all(|entry| small.contains(entry)));
                }
            }
            fs::write(&file, content).unwrap();
        }
        assert!(read(&folder.0).unwrap() == small);
    }

    #[test]
    fn refuses_impossible_table_sizes() {
        let folder = Folder::new("footer");
        create(&folder.0, &entries(6, 1_500_000)).unwrap();
        let table = folder.table();
        let mut content = fs::read(&table).unwrap();
        assert!(has_valid_footer(&content));

        let footer = content.len() - FOOTER_LEN;
        content[footer..footer + 7].fill(0xff);
        assert!(!has_valid_footer(&content));
        fs::write(&table, &content).unwrap();
        assert!(read(&folder.0).is_err());

        assert!(!has_valid_footer(&[]));
        assert!(!has_valid_footer(&[0; 100]));
    }
}
