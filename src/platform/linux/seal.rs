//! Encryption with a key that belongs to the user. Without a safe place for this key, nothing is written
//! and nothing is read.

use std::io;

use crate::platform::secret::Secret;

fn unavailable<T>() -> io::Result<T> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "there is no protected storage on Linux yet",
    ))
}

pub fn seal(_data: &[u8], _purpose: &str) -> io::Result<Vec<u8>> {
    unavailable()
}

pub fn open(_sealed: &[u8], _purpose: &str) -> io::Result<Secret> {
    unavailable()
}
