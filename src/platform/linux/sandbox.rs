//! Windows Sandbox has no equivalent that every distribution has: files cannot be tried apart.

use std::{
    io,
    path::{Path, PathBuf},
    process::Child,
};

pub fn program() -> Option<PathBuf> {
    None
}

pub fn configuration(_shared: &Path, _network: bool) -> String {
    String::new()
}

pub fn start(_program: &Path, _configuration: &Path) -> io::Result<Child> {
    Err(io::ErrorKind::Unsupported.into())
}

pub fn is_open() -> bool {
    false
}
