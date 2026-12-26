//! JSON files that are never left half written, nor taken for missing when they are not.

use std::{
    fmt, fs, io,
    path::Path,
    thread,
    time::{Duration, Instant},
};

use serde::{Serialize, de::DeserializeOwned};

/// Antivirus, backup and synchronisation programs can hold a file for a moment.
pub const READ_PATIENCE: Duration = Duration::from_secs(2);
/// Shorter, because the interface waits meanwhile.
const WRITE_PATIENCE: Duration = Duration::from_millis(500);

/// Why a file that exists gives nothing.
#[derive(Debug)]
pub enum ReadError {
    /// Used by another program, or forbidden.
    Refused(io::Error),
    /// The content is not the expected one.
    Damaged(serde_json::Error),
}

impl fmt::Display for ReadError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Refused(error) => error.fmt(formatter),
            Self::Damaged(error) => error.fmt(formatter),
        }
    }
}

/// Reads a file, or gives the default value only if there is no file.
pub fn read<T: DeserializeOwned + Default>(path: &Path) -> Result<T, ReadError> {
    let text = retry(READ_PATIENCE, || match fs::read(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        result => result.map(Some),
    })
    .map_err(ReadError::Refused)?;
    let Some(text) = text else {
        return Ok(T::default());
    };
    // Some editors of Windows add this mark at the start of the text.
    let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text);
    serde_json::from_slice(text).map_err(ReadError::Damaged)
}

/// Renames a file that cannot be understood, without replacing the ones set aside before.
pub fn set_aside(path: &Path) -> io::Result<()> {
    let mut target = path.with_extension("bad");
    let mut count = 1;
    while target.try_exists()? {
        count += 1;
        target = path.with_extension(format!("{count}.bad"));
    }
    retry(READ_PATIENCE, || fs::rename(path, &target))
}

pub fn write<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let mut text = serde_json::to_vec_pretty(value)?;
    text.push(b'\n');
    write_bytes(path, &text)
}

/// Replaces a file in one step: it is never half written.
pub fn write_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension("new");
    let written = retry(WRITE_PATIENCE, || {
        fs::write(&temporary, bytes)?;
        fs::File::options()
            .write(true)
            .open(&temporary)?
            .sync_all()?;
        fs::rename(&temporary, path)
    });
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

/// Does something again until it works, or until `patience` is over.
pub fn retry<T>(patience: Duration, mut action: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let start = Instant::now();
    loop {
        match action() {
            Err(_) if start.elapsed() < patience => thread::sleep(Duration::from_millis(100)),
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("brume-{name}-{}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn file(&self) -> PathBuf {
            self.0.join("list.json")
        }

        fn names(&self) -> Vec<String> {
            let entries = fs::read_dir(&self.0).unwrap();
            let mut names: Vec<_> = entries
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Opens a file as a program that shares it with nobody.
    #[cfg(windows)]
    fn lock(path: &Path) -> fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        let mut options = fs::File::options();
        options.read(true).share_mode(0).open(path).unwrap()
    }

    /// Files are not locked there: the rights of the file and of its folder refuse the same things.
    #[cfg(unix)]
    struct Lock(PathBuf);

    #[cfg(unix)]
    impl Lock {
        fn set(&self, folder: u32, file: u32) {
            use std::os::unix::fs::PermissionsExt;
            let rights = fs::Permissions::from_mode;
            fs::set_permissions(self.0.parent().unwrap(), rights(folder)).unwrap();
            fs::set_permissions(&self.0, rights(file)).unwrap();
        }
    }

    #[cfg(unix)]
    impl Drop for Lock {
        fn drop(&mut self) {
            self.set(0o700, 0o600);
        }
    }

    #[cfg(unix)]
    fn lock(path: &Path) -> Lock {
        let lock = Lock(path.to_owned());
        lock.set(0o500, 0);
        lock
    }

    /// Holds a file for a moment, during `action`.
    fn while_locked<T>(path: &Path, action: impl FnOnce() -> T) -> T {
        let lock = lock(path);
        thread::scope(|scope| {
            scope.spawn(move || {
                thread::sleep(Duration::from_millis(250));
                drop(lock);
            });
            action()
        })
    }

    #[test]
    fn only_a_missing_file_gives_the_default() {
        let folder = Folder::new("missing");
        let path = folder.file();
        assert_eq!(read::<Vec<u32>>(&path).unwrap(), [0; 0]);
        for damaged in ["", "[1, 2", "[1, \"two\"]"] {
            fs::write(&path, damaged).unwrap();
            let result = read::<Vec<u32>>(&path);
            assert!(matches!(result, Err(ReadError::Damaged(_))), "{damaged}");
            assert_eq!(fs::read_to_string(&path).unwrap(), damaged);
        }
        fs::write(&path, "[1]").unwrap();
        let _lock = lock(&path);
        let result = read::<Vec<u32>>(&path);
        assert!(matches!(result, Err(ReadError::Refused(_))));
        assert_eq!(folder.names(), ["list.json"]);
    }

    #[test]
    fn a_byte_order_mark_is_accepted() {
        let folder = Folder::new("mark");
        fs::write(folder.file(), "\u{feff}[1, 2]").unwrap();
        assert_eq!(read::<Vec<u32>>(&folder.file()).unwrap(), [1, 2]);
    }

    #[test]
    fn a_short_lock_changes_nothing() {
        let folder = Folder::new("lock");
        let path = folder.file();
        write(&path, &[1]).unwrap();
        while_locked(&path, || write(&path, &[2])).unwrap();
        assert_eq!(
            while_locked(&path, || read::<Vec<u32>>(&path)).unwrap(),
            [2]
        );

        let lock = lock(&path);
        assert!(write(&path, &[3]).is_err());
        drop(lock);
        assert_eq!(read::<Vec<u32>>(&path).unwrap(), [2]);
        assert_eq!(folder.names(), ["list.json"]);
    }

    #[test]
    fn files_set_aside_are_never_replaced() {
        let folder = Folder::new("aside");
        for text in ["a", "b", "c"] {
            fs::write(folder.file(), text).unwrap();
            set_aside(&folder.file()).unwrap();
        }
        let names = ["list.2.bad", "list.3.bad", "list.bad"];
        assert_eq!(folder.names(), names);
        let texts = names.map(|name| fs::read_to_string(folder.0.join(name)).unwrap());
        assert_eq!(texts, ["b", "c", "a"]);
    }
}
