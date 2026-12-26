//! The installer of a version, while it arrives.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use super::{Trouble, manifest};
use crate::platform::hash;

pub struct Receiving {
    file: fs::File,
    path: PathBuf,
    signed: manifest::File,
    received: u64,
}

impl Receiving {
    /// The name is the one that `Manifest::setup` expects: it cannot leave the folder.
    pub fn start(folder: &Path, signed: &manifest::File) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let path = folder.join(&signed.name);
        Ok(Self {
            file: fs::File::create(&path)?,
            path,
            signed: signed.clone(),
            received: 0,
        })
    }

    /// In hundredths.
    pub fn progress(&self) -> u64 {
        self.received * 100 / self.signed.size.max(1)
    }

    pub fn receive(&mut self, piece: &[u8]) -> Result<(), Trouble> {
        self.received += piece.len() as u64;
        if self.received > self.signed.size {
            return Err(Trouble::Content);
        }
        self.file.write_all(piece).map_err(|_| Trouble::Storage)
    }

    /// Tells whether the file is the one that was signed.
    pub fn finish(self) -> io::Result<bool> {
        self.file.sync_all()?;
        drop(self.file);
        is_signed(&fs::File::open(&self.path)?, &self.signed)
    }
}

pub fn is_signed(file: &fs::File, signed: &manifest::File) -> io::Result<bool> {
    Ok(file.metadata()?.len() == signed.size && hash::sha256(file)? == signed.sha256)
}
