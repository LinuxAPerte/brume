//! The uninstallation. It removes what the installation wrote, and nothing else.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use crate::{
    data::{self, SetAside},
    entry,
    failure::{Failure, Fault, at},
    install, installed,
    places::Places,
    platform::{files, shortcut},
    waiting::{self, MOMENT, retry},
};

/// What became of the data of the user.
#[derive(Debug)]
pub enum Data {
    /// There was none.
    Missing,
    Kept,
    Deleted,
    /// The folder was a link: only the link is deleted, and the data is still there.
    LinkedTo(PathBuf),
    /// This folder could not be deleted entirely.
    Left(Fault),
}

#[derive(Debug)]
pub struct Report {
    pub data: Data,
    /// The folder of the program also has files that do not come from Brume.
    pub has_other_files: bool,
}

/// Removes everything but the uninstaller itself and its list. `patience` is the time left to a Brume
/// that is closing.
pub fn run(places: &Places, deletes_data: bool, patience: Duration) -> Result<Report, Failure> {
    let _lock = waiting::lock(&places.lock, Duration::ZERO)?;
    let _program = waiting::hold_program(&places.program_file(), patience)?;
    let aside = if deletes_data {
        data::set_aside(&places.data, patience)?
    } else {
        None
    };
    if let Err(fault) = remove_program(places) {
        // The place of the data matters more than the first error, if it could not be put back.
        let put_back = aside.map_or(Ok(()), |aside| aside.put_back(&places.data));
        return Err(Failure::Unfinished(put_back.err().unwrap_or(fault)));
    }
    let data = match aside {
        Some(aside) => match (aside.delete(&places.data), aside) {
            (Err(fault), _) => Data::Left(fault),
            (Ok(()), SetAside::Folder(_)) => Data::Deleted,
            (Ok(()), SetAside::Link(target)) => Data::LinkedTo(target),
        },
        None if places.data.exists() => Data::Kept,
        None => Data::Missing,
    };
    Ok(Report {
        data,
        has_other_files: has_other_files(&places.program),
    })
}

fn remove_program(places: &Places) -> Result<(), Fault> {
    let launcher = places.launcher();
    for path in [&places.start_menu, &places.desktop] {
        if shortcut::target(path).is_ok_and(|target| files::is_same(&target, &launcher)) {
            remove_file(path)?;
            if path == &places.start_menu {
                shortcut::tell_desktop(path);
            }
        }
    }
    let folder = &places.program;
    let names = installed::read_list(folder);
    for name in &names {
        remove_file(&folder.join(name))?;
    }
    install::remove_leftovers(folder);
    install::remove_empty_folders(folder, names.iter().map(String::as_str));
    #[cfg(windows)]
    crate::links::forget(&places.registry).map_err(|reason| Fault {
        place: places.registry.place("Software"),
        reason,
    })?;
    // At the end: until then, the uninstallation can be started again.
    (places.registry.delete(entry::KEY)).map_err(|reason| Fault {
        place: places.registry.place(entry::KEY),
        reason,
    })
}

fn remove_file(path: &Path) -> Result<(), Fault> {
    let remove = || match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    };
    retry(MOMENT, remove).map_err(at(path))
}

fn has_other_files(folder: &Path) -> bool {
    let own = [installed::UNINSTALLER, installed::LIST, install::OLD];
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .any(|file| own.iter().all(|&name| file.file_name() != name))
}

/// Removes the uninstaller and its folder, from a copy of it. The folder stays if it has other files.
pub fn finish(places: &Places) -> Result<(), Fault> {
    let Ok(_lock) = waiting::lock(&places.lock, MOMENT) else {
        // Brume is being installed again: these files are the new ones.
        return Ok(());
    };
    if places.program_file().exists() {
        return Ok(());
    }
    let folder = &places.program;
    for name in [installed::UNINSTALLER, installed::LIST] {
        remove_file(&folder.join(name))?;
    }
    install::remove_leftovers(folder);
    match retry(MOMENT, || fs::remove_dir(folder)) {
        Err(error)
            if error.kind() != io::ErrorKind::DirectoryNotEmpty
                && error.kind() != io::ErrorKind::NotFound =>
        {
            Err(at(folder)(error))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
