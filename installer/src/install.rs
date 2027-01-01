//! The installation. Every step can be undone, so that a failure leaves the previous version as it was.

use std::{
    borrow::Cow,
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use crate::{
    entry,
    failure::{Failure, Fault, at},
    installed,
    package::Package,
    places::Places,
    platform::{
        files,
        shortcut::{self, Shortcut},
    },
    waiting::{self, MOMENT, retry},
};

/// Folder of the new files, before they take their place. No installed file can have this name.
const NEW: &str = ".new";
/// Folder of the replaced files, until the end. One that is still running stays there until it stops.
pub const OLD: &str = ".old";

type Undo<'a> = Box<dyn FnOnce() -> io::Result<()> + 'a>;

/// What an installation does, in this order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Files,
    Replacement,
    Shortcuts,
    Registration,
}

impl Step {
    pub const ALL: [Self; 4] = [
        Self::Files,
        Self::Replacement,
        Self::Shortcuts,
        Self::Registration,
    ];
}

/// Installs Brume, or replaces the installed version. `patience` is the time left to a Brume that is
/// closing. `reach` receives each step when it starts.
pub fn run(
    places: &Places,
    package: &Package,
    has_desktop_shortcut: bool,
    patience: Duration,
    reach: impl Fn(Step),
) -> Result<(), Failure> {
    let _lock = waiting::lock(&places.lock, Duration::ZERO)?;
    let program = waiting::hold_program(&places.program_file(), patience)?;
    let mut attempt = Attempt {
        places,
        done: Vec::new(),
        created: Vec::new(),
    };
    let Err(fault) = attempt.run(package, has_desktop_shortcut, reach) else {
        drop(program);
        // A file still held by another program is deleted by the next update.
        remove_leftovers(&places.program);
        return Ok(());
    };
    Err(if attempt.undo() {
        Failure::Undone(fault)
    } else {
        Failure::Unfinished(fault)
    })
}

/// Deletes the folders that an installation uses while it runs.
pub fn remove_leftovers(folder: &Path) {
    for name in [NEW, OLD] {
        let _ = fs::remove_dir_all(folder.join(name));
    }
}

/// Deletes the folders of these files, when nothing is left in them.
pub fn remove_empty_folders<'a>(folder: &Path, names: impl Iterator<Item = &'a str>) {
    let parents: BTreeSet<_> = names
        .flat_map(|name| Path::new(name).ancestors().skip(1))
        .filter(|parent| !parent.as_os_str().is_empty())
        .collect();
    for parent in parents.iter().rev() {
        let _ = fs::remove_dir(folder.join(parent));
    }
}

struct Attempt<'a> {
    places: &'a Places,
    /// How to undo each step, the oldest first.
    done: Vec<Undo<'a>>,
    created: Vec<PathBuf>,
}

impl Attempt<'_> {
    fn run(
        &mut self,
        package: &Package,
        has_desktop_shortcut: bool,
        reach: impl Fn(Step),
    ) -> Result<(), Fault> {
        reach(Step::Files);
        let folder = &self.places.program;
        let previous = installed::read_list(folder);
        let mut files: Vec<(&str, Cow<[u8]>)> = (package.files.iter())
            .map(|file| (file.name, file.content.into()))
            .collect();
        let list: String = (files.iter())
            .flat_map(|(name, _)| [name, "\r\n"])
            .collect();
        files.push((installed::UNINSTALLER, package.program.into()));
        files.push((installed::LIST, list.into_bytes().into()));

        self.create_folder(folder)?;
        // An installation that was cut leaves them.
        remove_leftovers(folder);
        for (name, content) in &files {
            let path = folder.join(NEW).join(name);
            write_new(&path, content).map_err(at(&path))?;
        }
        reach(Step::Replacement);
        for (name, _) in &files {
            self.replace(name)?;
        }
        let is_new = |name: &str| files.iter().any(|(new, _)| new.eq_ignore_ascii_case(name));
        let obsolete: Vec<_> = (previous.iter())
            .map(String::as_str)
            .filter(|name| !is_new(name))
            .collect();
        for name in &obsolete {
            self.set_aside(name)?;
        }

        reach(Step::Shortcuts);
        self.create_shortcut(&self.places.start_menu)?;
        if has_desktop_shortcut {
            self.create_shortcut(&self.places.desktop)?;
        }
        let size = files.iter().map(|(_, content)| content.len() as u64).sum();
        reach(Step::Registration);
        // The last step: the new version is known once everything is there.
        self.register(package.version, size)?;
        #[cfg(windows)]
        crate::links::declare(self.places);
        remove_empty_folders(folder, obsolete.into_iter());
        Ok(())
    }

    fn create_folder(&mut self, folder: &Path) -> Result<(), Fault> {
        let missing: Vec<_> = (folder.ancestors())
            .take_while(|folder| !folder.exists())
            .collect();
        for folder in missing.into_iter().rev() {
            fs::create_dir(folder).map_err(at(folder))?;
            self.created.push(folder.to_owned());
        }
        Ok(())
    }

    /// Puts a new file in its place.
    fn replace(&mut self, name: &str) -> Result<(), Fault> {
        self.set_aside(name)?;
        let folder = &self.places.program;
        let (new, path) = (folder.join(NEW).join(name), folder.join(name));
        self.create_folder(path.parent().unwrap_or(folder))?;
        retry(MOMENT, || fs::rename(&new, &path)).map_err(at(&path))?;
        self.done
            .push(Box::new(move || retry(MOMENT, || fs::rename(&path, &new))));
        Ok(())
    }

    /// Takes the current file away, if there is one.
    fn set_aside(&mut self, name: &str) -> Result<(), Fault> {
        let folder = &self.places.program;
        let (path, old) = (folder.join(name), folder.join(OLD).join(name));
        let Ok(current) = path.symlink_metadata() else {
            return Ok(());
        };
        if current.is_dir() {
            // It does not come from Brume, and may contain files of the user.
            return Err(at(&path)(io::ErrorKind::IsADirectory.into()));
        }
        fs::create_dir_all(old.parent().unwrap_or(folder)).map_err(at(&old))?;
        retry(MOMENT, || fs::rename(&path, &old)).map_err(at(&path))?;
        self.done
            .push(Box::new(move || retry(MOMENT, || fs::rename(&old, &path))));
        Ok(())
    }

    fn create_shortcut(&mut self, path: &Path) -> Result<(), Fault> {
        if let Some(folder) = path.parent() {
            self.create_folder(folder)?;
        }
        let before = fs::read(path).ok();
        // The one of a user who keeps such files elsewhere. The new entry takes the place of the link only.
        let link = fs::read_link(path).ok();
        let copy = path.to_owned();
        let is_in_menu = path == self.places.start_menu;
        self.done.push(Box::new(move || {
            match (link, before) {
                (None, Some(before)) => fs::write(&copy, before)?,
                (link, _) => {
                    match fs::remove_file(&copy) {
                        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                        _ => (),
                    }
                    if let Some(target) = link {
                        files::link(&target, &copy)?;
                    }
                }
            }
            if is_in_menu {
                shortcut::tell_desktop(&copy);
            }
            Ok(())
        }));
        let shortcut = Shortcut {
            target: &self.places.launcher(),
            arguments: &self.places.program_options(),
            folder: self.places.start_folder(),
        };
        shortcut::create(path, &shortcut).map_err(at(path))?;
        if is_in_menu {
            shortcut::tell_desktop(path);
        }
        Ok(())
    }

    fn register(&mut self, version: &str, size: u64) -> Result<(), Fault> {
        let registry = &self.places.registry;
        let fault = |reason| Fault {
            place: registry.place(entry::KEY),
            reason,
        };
        let values = entry::values(self.places, version, size);
        let names: Vec<_> = values.iter().map(|(name, _)| *name).collect();
        let before = registry.read(entry::KEY, &names).map_err(fault)?;
        self.done.push(Box::new(move || {
            if before.is_empty() {
                registry.delete(entry::KEY)
            } else {
                registry.write(entry::KEY, &before)
            }
        }));
        registry.write(entry::KEY, &values).map_err(fault)
    }

    /// Tells whether everything is as before.
    fn undo(self) -> bool {
        let mut is_undone = true;
        for undo in self.done.into_iter().rev() {
            is_undone &= undo().is_ok();
        }
        // Otherwise the folder of the replaced files has the only copy of some of them.
        if is_undone {
            remove_leftovers(&self.places.program);
        }
        for folder in self.created.iter().rev() {
            let _ = fs::remove_dir(folder);
        }
        is_undone
    }
}

/// Writes the file down to the disk: after a power cut, a renamed file must not be empty.
pub fn write_new(path: &Path, content: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut file = files::create(path, content)?;
    io::Write::write_all(&mut file, content)?;
    file.sync_all()
}

#[cfg(test)]
mod tests;
