//! Files that can harm the computer. They wait in a folder of Brume, under a name that Windows cannot
//! start, until the user keeps or deletes them.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    thread,
};

use super::{App, free_path::free_path};
use crate::{
    engine::downloads::{DownloadState, FileCheck},
    platform::{
        files, hash,
        signature::{self, Signature},
    },
    privacy::origin_mark,
};

/// No program opens the files that end like this.
const EXTENSION: &str = "brume";

/// Where a file is until the user answers.
pub struct Waiting {
    pub file: PathBuf,
    /// The user accepted to replace the file that has the same name.
    replaces: bool,
    pub is_moving: bool,
    /// The user answers for it. Otherwise it goes to its folder once it is described.
    pub asks: bool,
}

/// What Windows says about a file that can harm the computer.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Inspection {
    #[default]
    Running,
    Done {
        sha256: String,
        signature: Signature,
    },
    /// The file cannot be read, or an antivirus has removed it.
    Failed,
}

impl Inspection {
    fn of(file: &Path, name: &Path) -> Self {
        match (
            File::open(file).and_then(hash::sha256),
            signature::check(file, name),
        ) {
            (Ok(sha256), Ok(signature)) => Self::Done { sha256, signature },
            _ => Self::Failed,
        }
    }
}

impl Waiting {
    pub fn new(folder: &Path, id: u32, replaces: bool, asks: bool) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        Ok(Self {
            file: folder.join(format!("{id}.{EXTENSION}")),
            replaces,
            asks,
            is_moving: false,
        })
    }

    /// Of a file that is received. Without a question, it is on its way until it is in its folder.
    pub fn state(&self) -> DownloadState {
        if self.asks {
            DownloadState::Dangerous
        } else {
            DownloadState::Running
        }
    }
}

/// Why a kept file is not in its folder.
enum NotKept {
    /// It is no longer the one that was described.
    Changed,
    Failed,
}

/// Moves a kept file to its folder, if it still has the fingerprint that the user has seen.
fn keep(
    file: &Path,
    described: Option<String>,
    wanted: &Path,
    replaces: bool,
) -> Result<PathBuf, NotKept> {
    if let Some(described) = described {
        let found = File::open(file).and_then(hash::sha256);
        if found.map_err(|_| NotKept::Failed)? != described {
            return Err(NotKept::Changed);
        }
    }
    release(file, wanted, replaces).map_err(|_| NotKept::Failed)
}

/// Moves a kept file to its folder. Returns its path, which has a number when the name is taken.
fn release(file: &Path, wanted: &Path, replaces: bool) -> io::Result<PathBuf> {
    let folder = wanted.parent().unwrap_or(wanted);
    let name = wanted.file_name().unwrap_or_default().to_string_lossy();
    loop {
        let path = if replaces {
            wanted.to_owned()
        } else {
            free_path(folder, &name, Path::exists)
        };
        match files::move_file(file, &path, replaces) {
            // Another file has just taken this name.
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && !replaces => {}
            result => {
                result?;
                // Not every disk keeps a mark.
                let _ = origin_mark::clean(&path);
                return Ok(path);
            }
        }
    }
}

impl App {
    /// The engine also refuses the files that already wait for the user.
    pub(super) fn check_file(&self, check: FileCheck) {
        let mut waiting = self
            .downloads
            .items
            .iter()
            .filter_map(|item| item.waiting.as_ref());
        // The others can be saved by a page, in a place chosen by the user.
        if waiting.any(|waiting| waiting.file == check.path) {
            check.accept();
        }
    }

    /// A file that can harm the computer has been received. The user is asked what to do with it, unless they
    /// turned that off: its details still say who made it.
    pub(super) fn inspect_file(&mut self, id: u32) {
        let Some(item) = self.downloads.get_mut(id) else {
            return;
        };
        item.inspection = Some(Inspection::Running);
        let asks = item.waiting.as_ref().is_none_or(|waiting| waiting.asks);
        let (file, name) = (item.location().to_owned(), item.path.clone());
        let remote = self.queue.remote();
        thread::spawn(move || {
            let inspection = Inspection::of(&file, &name);
            remote.run(move |app| {
                let Some(item) = app.downloads.get_mut(id) else {
                    return;
                };
                item.inspection = Some(inspection);
                if item.waiting.as_ref().is_some_and(|waiting| !waiting.asks) {
                    app.keep_file(id);
                }
            });
        });
        if asks {
            self.open_panel("file-check");
        }
    }

    pub(super) fn keep_file(&mut self, id: u32) {
        let Some(item) = self.downloads.get_mut(id) else {
            return;
        };
        if !item.is_received() {
            return;
        }
        let Some(waiting) = item.waiting.as_mut().filter(|waiting| !waiting.is_moving) else {
            return;
        };
        let described = match &item.inspection {
            Some(Inspection::Done { sha256, .. }) => Some(sha256.clone()),
            Some(Inspection::Failed) => None,
            // The user cannot answer for a file that is still being read.
            Some(Inspection::Running) | None => return,
        };
        waiting.is_moving = true;
        let (file, replaces) = (waiting.file.clone(), waiting.replaces);
        let wanted = item.path.clone();
        let remote = self.queue.remote();
        // Another disk can be slow.
        thread::spawn(move || {
            let result = keep(&file, described, &wanted, replaces);
            remote.run(move |app| app.file_released(id, result));
        });
    }

    fn file_released(&mut self, id: u32, result: Result<PathBuf, NotKept>) {
        let Some(item) = self.downloads.get_mut(id) else {
            return;
        };
        match result {
            Ok(path) => {
                item.path = path;
                item.waiting = None;
            }
            Err(reason) => {
                if let Some(waiting) = &mut item.waiting {
                    waiting.is_moving = false;
                    // Something is wrong with this one: the user decides.
                    waiting.asks = true;
                }
                if matches!(reason, NotKept::Failed) {
                    return self.toast("save-failed");
                }
                item.analysis = None;
                item.is_sent = false;
                self.inspect_file(id);
                self.toast("file-changed");
            }
        }
    }

    pub(super) fn delete_file(&mut self, id: u32) {
        let Some(item) = self.downloads.get_mut(id) else {
            return;
        };
        if item.state() != DownloadState::Dangerous
            || item
                .waiting
                .as_ref()
                .is_some_and(|waiting| waiting.is_moving)
        {
            return;
        }
        match fs::remove_file(item.location()) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => self.toast("delete-failed"),
            _ => item.is_deleted = true,
        }
    }

    /// Nobody can answer any more for the files that still wait.
    pub(super) fn empty_quarantine(&self) {
        let _ = fs::remove_dir_all(&self.paths.waiting);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("brume-quarantine-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_kept_file_never_replaces_another_one_by_surprise() {
        let folder = Folder::new("keep");
        let file = folder.0.join("1.brume");
        let wanted = folder.0.join("setup é & co.exe");
        fs::write(&wanted, "mine").unwrap();
        fs::write(&file, "new").unwrap();
        let path = release(&file, &wanted, false).unwrap();
        assert_eq!(path, folder.0.join("setup é & co (1).exe"));
        assert_eq!(fs::read_to_string(&wanted).unwrap(), "mine");
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        let mark = fs::read_to_string(format!("{}:Zone.Identifier", path.display()));
        // Only Windows is more careful with a file that has a mark.
        assert_eq!(
            mark.is_ok_and(|mark| mark.contains("ZoneId=3")),
            cfg!(windows)
        );
        assert!(!file.exists());

        fs::write(&file, "newer").unwrap();
        assert_eq!(release(&file, &wanted, true).unwrap(), wanted);
        assert_eq!(fs::read_to_string(&wanted).unwrap(), "newer");
        assert!(release(&file, &wanted, true).is_err());
        assert_eq!(fs::read_to_string(&wanted).unwrap(), "newer");
    }

    #[test]
    fn an_unreadable_file_is_not_described() {
        let folder = Folder::new("inspect");
        let file = folder.0.join("1.brume");
        let name = Path::new("a.exe");
        assert_eq!(Inspection::of(&file, name), Inspection::Failed);
        fs::write(&file, "abc").unwrap();
        let Inspection::Done { sha256, signature } = Inspection::of(&file, name) else {
            panic!("not inspected");
        };
        assert!(sha256.starts_with("ba7816bf"));
        #[cfg(windows)]
        let unsigned = Signature::Absent;
        // Linux has no signature that every program could carry.
        #[cfg(target_os = "linux")]
        let unsigned = Signature::Unknown;
        assert_eq!(signature, unsigned);
    }
}
