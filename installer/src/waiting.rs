//! Files that another program holds for a moment: Brume while it closes, or an antivirus that reads a
//! new file.

use std::{
    fs::File,
    io,
    path::Path,
    thread,
    time::{Duration, Instant},
};

use crate::{
    failure::{Failure, at},
    platform::files::{self, Lock, is_held, is_passing},
};

/// Time left to a program that should not hold the file for long.
pub const MOMENT: Duration = Duration::from_secs(3);

const PAUSE: Duration = Duration::from_millis(50);

/// Tries again while the file is held by another program.
pub fn retry<T>(patience: Duration, action: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    retry_if(patience, action, is_passing)
}

fn retry_if<T>(
    patience: Duration,
    mut action: impl FnMut() -> io::Result<T>,
    is_temporary: impl Fn(&io::Error) -> bool,
) -> io::Result<T> {
    let deadline = Instant::now() + patience;
    loop {
        match action() {
            Err(error) if is_temporary(&error) && Instant::now() < deadline => {
                thread::sleep(PAUSE);
            }
            result => return result,
        }
    }
}

/// Waits until Brume is closed, then keeps it from starting until the returned file is closed. Gives no
/// file if the program is not there.
pub fn hold_program(program: &Path, patience: Duration) -> Result<Option<File>, Failure> {
    match retry_if(patience, || files::hold(program), is_held) {
        Ok(file) => Ok(Some(file)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) if is_held(&error) => Err(Failure::ProgramInUse),
        Err(error) => Err(Failure::Undone(at(program)(error))),
    }
}

/// Keeps other installers and uninstallers away until the returned lock is dropped, which deletes its file.
pub fn lock(path: &Path, patience: Duration) -> Result<Lock, Failure> {
    match retry(patience, || files::lock(path)) {
        Err(error) if is_held(&error) => Err(Failure::AlreadyAtWork),
        result => result.map_err(|error| Failure::Undone(at(path)(error))),
    }
}
