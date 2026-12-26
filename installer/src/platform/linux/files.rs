//! How Linux holds the files. It lets a running program be replaced and a file in use be deleted, so the programs
//! that run have to be looked for.

use std::{
    fs::{self, DirBuilder, File, OpenOptions, TryLockError},
    io,
    ops::Deref,
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

/// Makes a link to a file.
pub use std::os::unix::fs::symlink as link;

/// The file is deleted with it.
#[derive(Debug)]
pub struct Lock {
    file: File,
    path: PathBuf,
}

impl Deref for Lock {
    type Target = File;

    fn deref(&self) -> &File {
        &self.file
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        // Before the lock goes: nobody else can hold this file yet.
        let _ = fs::remove_file(&self.path);
    }
}

pub fn is_held(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::ExecutableFileBusy | io::ErrorKind::WouldBlock
    )
}

pub fn is_passing(error: &io::Error) -> bool {
    is_held(error)
}

/// Fails while the program runs. As long as the file is open for writing, Linux does not start it.
pub fn hold(program: &Path) -> io::Result<File> {
    if is_running(program)? {
        return Err(io::ErrorKind::ExecutableFileBusy.into());
    }
    OpenOptions::new().write(true).open(program)
}

/// Some kernels of 2024 let a running program be opened for writing.
fn is_running(program: &Path) -> io::Result<bool> {
    let program = program.canonicalize()?;
    // The processes of the other users cannot be read, and do not come from this folder.
    let programs = fs::read_dir("/proc")?
        .flatten()
        .filter_map(|process| fs::read_link(process.path().join("exe")).ok());
    Ok(programs.into_iter().any(|running| running == program))
}

fn try_lock(file: &File) -> io::Result<()> {
    file.try_lock().map_err(|error| match error {
        TryLockError::WouldBlock => io::ErrorKind::WouldBlock.into(),
        TryLockError::Error(error) => error,
    })
}

pub fn lock(path: &Path) -> io::Result<Lock> {
    // A new account does not always have the folder of its programs, and the first one that needs it makes it.
    if let Some(folder) = path.parent() {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)?;
    }
    loop {
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)?;
        try_lock(&file)?;
        // The former owner may have deleted it meanwhile.
        if fs::metadata(path)
            .is_ok_and(|now| file.metadata().is_ok_and(|own| own.ino() == now.ino()))
        {
            return Ok(Lock {
                file,
                path: path.to_owned(),
            });
        }
    }
}

/// The programs and the scripts can be started, by this user only as everything else in the folder.
pub fn create(path: &Path, content: &[u8]) -> io::Result<File> {
    let is_program = content.starts_with(b"\x7fELF") || content.starts_with(b"#!");
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(if is_program { 0o755 } else { 0o644 })
        .open(path)
}

/// Brume locks this file as long as it uses the folder, see `src/platform/linux/instance.rs`.
pub fn rename_unused(folder: &Path, name: &Path) -> io::Result<()> {
    let _lock = match File::options().write(true).open(folder.join("lock")) {
        Ok(file) => {
            try_lock(&file)?;
            Some(file)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    fs::rename(folder, name)
}

/// Removes a link that leads to a folder, and not what it leads to.
pub fn remove_link(path: &Path) -> io::Result<()> {
    fs::remove_file(path)
}

pub fn is_same(one: &Path, other: &Path) -> bool {
    one == other
}
