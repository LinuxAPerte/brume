//! How Windows holds the files, and what it says of those that another program holds.

use std::{
    fs::{self, File, OpenOptions},
    io,
    os::windows::fs::OpenOptionsExt,
    path::Path,
};

use windows::Win32::{
    Foundation::{ERROR_ACCESS_DENIED, ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION},
    Storage::FileSystem::{FILE_FLAG_DELETE_ON_CLOSE, FILE_SHARE_DELETE, FILE_SHARE_READ},
};

/// Makes a link to a file.
pub use std::os::windows::fs::symlink_file as link;

/// Deleted when it is closed.
pub type Lock = File;

fn is_error(error: &io::Error, code: u32) -> bool {
    error.raw_os_error() == Some(code as i32)
}

pub fn is_held(error: &io::Error) -> bool {
    is_error(error, ERROR_SHARING_VIOLATION.0) || is_error(error, ERROR_LOCK_VIOLATION.0)
}

/// Windows also refuses the access to a file that is being deleted, or to the parent of an open one.
pub fn is_passing(error: &io::Error) -> bool {
    is_held(error) || is_error(error, ERROR_ACCESS_DENIED.0)
}

/// Windows does not let a running program be opened for writing, but lets it be renamed: without this, an update
/// would seem to work while the old version is open. The program does not start as long as the file is open.
pub fn hold(program: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_DELETE).0)
        .open(program)
}

pub fn lock(path: &Path) -> io::Result<Lock> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)
        .open(path)
}

pub fn create(path: &Path, _content: &[u8]) -> io::Result<File> {
    File::create_new(path)
}

/// Windows refuses it when a file of the folder is open.
pub fn rename_unused(folder: &Path, name: &Path) -> io::Result<()> {
    fs::rename(folder, name)
}

/// Removes a link that leads to a folder, and not what it leads to.
pub fn remove_link(path: &Path) -> io::Result<()> {
    fs::remove_dir(path)
}

/// Windows does not tell capitals from small letters.
pub fn is_same(one: &Path, other: &Path) -> bool {
    one.to_string_lossy().to_lowercase() == other.to_string_lossy().to_lowercase()
}
