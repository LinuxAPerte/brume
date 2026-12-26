//! The copy of the uninstaller that deletes the uninstaller.
//!
//! Windows does not delete a program that is running, and only an administrator can ask for it at the
//! next start of the computer. So the last step runs from a copy in the temporary folder. This copy is
//! opened with a flag that deletes it when the file is closed for the last time. The flag has no effect
//! while the program runs from the file, which is still the case when Windows closes the files of a
//! program that ends. So the copy also gives the open file to `sort`, a small program of Windows that
//! waits for the end of its input, and that is the last one to close it.

use std::{
    env,
    fs::{self, File, OpenOptions},
    io, mem,
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    path::PathBuf,
    process::{self, Child, Command, Stdio},
};

use windows::Win32::{
    Storage::FileSystem::{DELETE, FILE_FLAG_DELETE_ON_CLOSE, FILE_SHARE_DELETE, FILE_SHARE_READ},
    System::Threading::CREATE_NO_WINDOW,
};

use super::{folders, process::give_to_children};
use crate::failure::{Fault, at};

/// The copy, which waits for the end of this process.
pub struct Copy {
    _process: Child,
    _file: File,
}

/// Starts a copy of this program with these options.
pub fn start(options: &[String]) -> io::Result<Copy> {
    let path = env::temp_dir().join(format!("brume-uninstall-{}.exe", process::id()));
    fs::copy(env::current_exe()?, &path)?;
    let file = OpenOptions::new()
        .access_mode(DELETE.0)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_DELETE).0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)
        .open(&path)
        .inspect_err(|_| {
            let _ = fs::remove_file(&path);
        })?;
    give_to_children(&file)?;
    let process = Command::new(&path)
        .args(options)
        .stdin(Stdio::piped())
        .current_dir(system_folder()?)
        .spawn()?;
    Ok(Copy {
        _process: process,
        _file: file,
    })
}

/// In the copy, as its very last action: gives its open file to `sort`, which outlives it.
pub fn delete_after_the_end() -> Result<(), Fault> {
    let start = || {
        let folder = system_folder()?;
        Command::new(folder.join("sort.exe"))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW.0)
            .current_dir(folder)
            .spawn()
    };
    let own_path = env::current_exe().unwrap_or_default();
    // The input of `sort` is closed by Windows when this process ends, about two milliseconds before
    // the file can be deleted. `sort` needs five times longer to start. Started any sooner, it would
    // already be waiting, and would close the file too early.
    start().map(mem::forget).map_err(at(&own_path))
}

/// In the copy: waits for the end of the program that started it.
pub fn wait_for_the_other() {
    // Nothing is ever written there: the reading stops with the other program.
    let _ = io::copy(&mut io::stdin(), &mut io::sink());
}

/// The folder of a running program cannot be deleted, so these programs run from this one.
fn system_folder() -> io::Result<PathBuf> {
    folders::system().ok_or_else(|| io::ErrorKind::NotFound.into())
}
