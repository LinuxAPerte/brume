//! The folder of the data of the user.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process,
    time::Duration,
};

use crate::{
    failure::{Failure, Fault, at},
    platform::files,
    waiting::{MOMENT, retry},
};

/// The data, taken away from Brume but not deleted yet.
pub enum SetAside {
    Folder(PathBuf),
    /// The folder is a link. What it leads to was not chosen by Brume, and is never deleted.
    Link(PathBuf),
}

/// Renames the folder, unless it is in use, so that nothing is deleted while Brume runs. `patience` is the time left to the engine, which stops a little after Brume.
pub fn set_aside(data: &Path, patience: Duration) -> Result<Option<SetAside>, Failure> {
    let metadata = match data.symlink_metadata() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        metadata => metadata.map_err(|error| Failure::Undone(at(data)(error)))?,
    };
    if metadata.is_symlink() {
        let target = fs::read_link(data).map_err(|error| Failure::Undone(at(data)(error)))?;
        return Ok(Some(SetAside::Link(target)));
    }
    let name = format!("Brume-deleted-{}", process::id());
    let folder = data.with_file_name(name);
    retry(patience, || files::rename_unused(data, &folder)).map_err(|_| Failure::DataInUse)?;
    Ok(Some(SetAside::Folder(folder)))
}

impl SetAside {
    pub fn put_back(&self, data: &Path) -> Result<(), Fault> {
        match self {
            Self::Folder(folder) => retry(MOMENT, || fs::rename(folder, data)).map_err(at(folder)),
            Self::Link(_) => Ok(()),
        }
    }

    /// Deletes the data. The links that it contains are deleted, never followed.
    pub fn delete(&self, data: &Path) -> Result<(), Fault> {
        match self {
            Self::Folder(folder) => {
                retry(MOMENT, || fs::remove_dir_all(folder)).map_err(at(folder))
            }
            Self::Link(_) => files::remove_link(data).map_err(at(data)),
        }
    }
}
