//! Everywhere the installer writes. The tests give other places, so that they never touch the ones of
//! the user.

use std::path::{Path, PathBuf};

use crate::{
    installed,
    platform::{folders, registry::Registry},
};

#[cfg(windows)]
const SHORTCUT: &str = "Brume.lnk";
#[cfg(windows)]
const PROGRAM: &str = r"Programs\Brume";

/// The name that the windows of Brume give to the desktop.
#[cfg(target_os = "linux")]
const SHORTCUT: &str = "brume.desktop";
/// It cannot be told from the folder of the data by its capital alone.
#[cfg(target_os = "linux")]
const PROGRAM: &str = "brume-app";

pub struct Places {
    /// Folder of the program. It is not the one of the data.
    pub program: PathBuf,
    /// Folder of the data of the user, chosen by Brume itself in `src/app/start.rs`.
    pub data: PathBuf,
    /// Held by the installer or the uninstaller at work.
    pub lock: PathBuf,
    pub start_menu: PathBuf,
    pub desktop: PathBuf,
    pub registry: Registry,
    /// Folder that contains all the others, in the tests.
    root: Option<PathBuf>,
}

impl Places {
    /// The places of the current user. `None` if the system does not know them.
    pub fn of_user() -> Option<Self> {
        let local = folders::local_data()?;
        Some(Self {
            program: local.join(PROGRAM),
            data: local.join("Brume"),
            lock: local.join("Brume-setup.lock"),
            start_menu: folders::start_menu()?.join(SHORTCUT),
            desktop: folders::desktop()?.join(SHORTCUT),
            #[cfg(windows)]
            registry: Registry::CurrentUser,
            #[cfg(target_os = "linux")]
            registry: Registry::File(local.join(PROGRAM).join(installed::REGISTRY)),
            root: None,
        })
    }

    /// The same places, all under one folder.
    pub fn under(root: &Path) -> Self {
        let local = root.join("Local");
        Self {
            program: local.join(PROGRAM),
            data: local.join("Brume"),
            lock: local.join("Brume-setup.lock"),
            start_menu: root.join("Start menu").join(SHORTCUT),
            desktop: root.join("Desktop").join(SHORTCUT),
            #[cfg(windows)]
            registry: Registry::File(root.join("registry.hiv")),
            #[cfg(target_os = "linux")]
            registry: Registry::File(local.join(PROGRAM).join(installed::REGISTRY)),
            root: Some(root.to_owned()),
        }
    }

    pub fn program_file(&self) -> PathBuf {
        self.program.join(installed::PROGRAM)
    }

    /// What starts Brume. On Linux, a script looks at the computer first.
    pub fn launcher(&self) -> PathBuf {
        self.program.join(installed::LAUNCHER)
    }

    /// Folder where Brume starts. It is not the one of the program: Windows would not delete it while
    /// another application opened from Brume is running.
    pub fn start_folder(&self) -> &Path {
        self.data.parent().unwrap_or(&self.data)
    }

    /// Options that keep Brume in these places.
    pub fn program_options(&self) -> Vec<String> {
        match self.root {
            Some(_) => vec!["--data-dir".into(), self.data.display().to_string()],
            None => Vec::new(),
        }
    }

    /// Options that keep the uninstaller in these places.
    #[cfg(windows)]
    pub fn uninstaller_options(&self) -> Vec<String> {
        match &self.root {
            Some(root) => vec!["--places".into(), root.display().to_string()],
            None => Vec::new(),
        }
    }
}
