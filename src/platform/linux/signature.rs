//! Signature of the files. Programs for Linux do not carry one that the system checks.

use std::{io, path::Path};

use crate::platform::signature::Signature;

pub fn check(_file: &Path, _name: &Path) -> io::Result<Signature> {
    Ok(Signature::Unknown)
}
