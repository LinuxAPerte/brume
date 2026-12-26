//! Copies of the files of another browser. The originals are only read, never opened by a database.

use std::{
    fs, io,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use super::ReadError;
use crate::storage::sqlite::Database;

/// Windows: another program uses the file, or a part of it.
const SHARING_ERRORS: [i32; 2] = [32, 33];
/// A browser that writes meanwhile would give a copy that mixes two versions.
const ATTEMPTS: u32 = 5;
const PAUSE: Duration = Duration::from_millis(200);
const MAX_SIZE: u64 = 1 << 30;

/// Folder of the copies. It is deleted with them.
pub struct Snapshot(PathBuf);

impl Snapshot {
    pub fn new(folder: PathBuf) -> io::Result<Self> {
        // The copies of an import that was interrupted.
        remove(&folder)?;
        fs::create_dir_all(&folder)?;
        Ok(Self(folder))
    }

    /// Copies a file with the ones that complete it, given by the end of their name. Returns `None` if the
    /// file does not exist.
    pub fn copy(&self, file: &Path, companions: &[&str]) -> Result<Option<PathBuf>, ReadError> {
        if !file.exists() {
            return Ok(None);
        }
        let name = file.file_name().unwrap_or_default();
        let paths: Vec<_> = [""]
            .iter()
            .chain(companions)
            .map(|end| {
                let named = |mut name: std::ffi::OsString| {
                    name.push(end);
                    name
                };
                (
                    PathBuf::from(named(file.into())),
                    self.0.join(named(name.into())),
                )
            })
            .collect();
        for _ in 0..ATTEMPTS {
            let before = versions(&paths);
            if before.iter().flatten().any(|(size, _)| *size > MAX_SIZE) {
                return Err(ReadError::Damaged);
            }
            for (from, to) in &paths {
                remove(to)?;
                match fs::copy(from, to) {
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    result => {
                        result?;
                    }
                }
            }
            if versions(&paths) == before {
                return Ok(Some(paths[0].1.clone()));
            }
            thread::sleep(PAUSE);
        }
        Err(ReadError::Busy)
    }

    /// Opens a copy of a database, with the last changes of the browser.
    pub fn database(&self, file: &Path) -> Result<Option<Database>, ReadError> {
        let copy = self.copy(file, &["-wal", "-journal"])?;
        Ok(copy.map(|copy| Database::open(&copy)).transpose()?)
    }
}

impl Drop for Snapshot {
    fn drop(&mut self) {
        let _ = remove(&self.0);
    }
}

/// Size and date of each file that exists.
fn versions(paths: &[(PathBuf, PathBuf)]) -> Vec<Option<(u64, std::time::SystemTime)>> {
    paths
        .iter()
        .map(|(from, _)| {
            let metadata = from.metadata().ok()?;
            Some((metadata.len(), metadata.modified().ok()?))
        })
        .collect()
}

pub fn remove(path: &Path) -> io::Result<()> {
    let result = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    match result {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

impl From<io::Error> for ReadError {
    fn from(error: io::Error) -> Self {
        match error.raw_os_error() {
            Some(code) if SHARING_ERRORS.contains(&code) => Self::Busy,
            _ => Self::Damaged,
        }
    }
}
