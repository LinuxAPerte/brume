//! Files opened in Windows Sandbox. Only a copy of the file is shared, and it is deleted afterwards.

use std::{
    fs, io, mem,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use super::App;
use crate::platform::sandbox;

/// Time between two looks at a sandbox on screen.
const INTERVAL: Duration = Duration::from_secs(2);
/// Time left to the sandbox to show its window.
const START_DELAY: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SandboxState {
    /// Windows does not offer it, or the user has not turned it on.
    #[default]
    Missing,
    Ready,
    /// Brume has opened a file in it.
    Busy,
}

/// What a session needs on the disk: the copy of the file alone in its folder, and the configuration
/// next to this folder, where the sandbox cannot see it.
struct Session {
    folder: PathBuf,
}

impl Session {
    fn prepare(folder: &Path, file: &Path, name: &Path, network: bool) -> io::Result<Self> {
        // A former copy may still be there.
        let _ = remove(folder);
        let shared = folder.join("file");
        fs::create_dir_all(&shared)?;
        let session = Self {
            folder: folder.to_owned(),
        };
        let copy = shared.join(name.file_name().unwrap_or_default());
        fs::copy(file, &copy)?;
        let mut permissions = copy.metadata()?.permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&copy, permissions)?;
        fs::write(
            session.configuration(),
            sandbox::configuration(&shared, network),
        )?;
        Ok(session)
    }

    fn configuration(&self) -> PathBuf {
        self.folder.join("brume.wsb")
    }

    /// Returns when the sandbox is closed. If none was seen after `patience`, the copy stays until the
    /// next start: the sandbox of another version of Windows can have other names, and still use it.
    fn run(self, program: &Path, patience: Duration, is_open: impl Fn() -> bool) -> io::Result<()> {
        let mut first = sandbox::start(program, &self.configuration())?;
        // The first program can leave its place to another one.
        let mut waited = Duration::ZERO;
        while first.try_wait()?.is_none() || (waited < patience && !is_open()) {
            thread::sleep(INTERVAL);
            waited += INTERVAL;
        }
        if !is_open() {
            mem::forget(self);
            return Ok(());
        }
        while is_open() {
            thread::sleep(INTERVAL);
        }
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // The service of the sandbox can keep the file for a moment.
        for _ in 0..10 {
            if remove(&self.folder).is_ok() {
                return;
            }
            thread::sleep(INTERVAL);
        }
    }
}

/// Deletes the folder of a session. Windows refuses to delete a read-only file.
fn remove(folder: &Path) -> io::Result<()> {
    if let Ok(files) = fs::read_dir(folder.join("file")) {
        for file in files.flatten() {
            let path = file.path();
            let mut permissions = path.symlink_metadata()?.permissions();
            #[allow(
                clippy::permissions_set_readonly_false,
                reason = "it is only an attribute on Windows"
            )]
            permissions.set_readonly(false);
            fs::set_permissions(&path, permissions)?;
        }
    }
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The sandbox does not know the proxy: its connections would be direct.
fn has_network(is_wanted: bool, is_mullvad: bool) -> bool {
    is_wanted && !is_mullvad
}

impl App {
    pub(super) fn sandbox_state(&self) -> SandboxState {
        // It is only offered for a file, and the answer is on the disk.
        if self.downloads.items.is_empty() {
            return SandboxState::Missing;
        }
        match (self.is_sandbox_open, sandbox::program()) {
            (true, _) => SandboxState::Busy,
            (false, Some(_)) => SandboxState::Ready,
            (false, None) => SandboxState::Missing,
        }
    }

    /// Shares a copy of a downloaded file with a new sandbox. The user starts the file there.
    pub(super) fn open_in_sandbox(&mut self, id: u32, network: bool) {
        let folder = self.paths.sandbox.clone();
        let network = has_network(network, self.settings.mullvad);
        let Some(item) = self.downloads.get_mut(id).filter(|item| item.is_received()) else {
            return;
        };
        let (file, name) = (item.location().to_owned(), item.path.clone());
        let Some(program) = sandbox::program() else {
            return self.toast("sandbox-missing");
        };
        if self.is_sandbox_open || sandbox::is_open() {
            return self.toast("sandbox-busy");
        }
        self.is_sandbox_open = true;
        let remote = self.queue.remote();
        thread::spawn(move || {
            let result = Session::prepare(&folder, &file, &name, network)
                .and_then(|session| session.run(&program, START_DELAY, sandbox::is_open));
            remote.run(move |app| {
                app.is_sandbox_open = false;
                if result.is_err() {
                    app.toast("sandbox-failed");
                }
            });
        });
    }

    /// Deletes the copy left by a sandbox that was closed after Brume.
    pub(super) fn empty_sandbox(&self) {
        let folder = self.paths.sandbox.clone();
        thread::spawn(move || {
            if folder.exists() && !sandbox::is_open() {
                let _ = remove(&folder);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// Stands for the program of the sandbox, which the tests never start: it ends at once.
    fn harmless_program() -> PathBuf {
        Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32\\where.exe")
    }

    #[test]
    #[cfg_attr(not(windows), ignore = "there is no sandbox to start on Linux")]
    fn a_session_shares_a_copy_then_forgets_it() {
        let name = format!("brume-sandbox-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("7.brume");
        fs::write(&file, "program").unwrap();
        let session = folder.join("session");
        let hostile = Path::new("C:\\d\\l'été & co %PATH% (1).pdf.exe");
        let prepared = Session::prepare(&session, &file, hostile, false).unwrap();

        let shared: Vec<_> = fs::read_dir(session.join("file"))
            .unwrap()
            .map(|entry| entry.unwrap())
            .collect();
        assert_eq!(shared.len(), 1);
        assert_eq!(shared[0].file_name(), hostile.file_name().unwrap());
        assert!(shared[0].metadata().unwrap().permissions().readonly());
        let text = fs::read_to_string(prepared.configuration()).unwrap();
        // The name of the file is not in the configuration: nothing of it can change an option.
        assert!(!text.contains("PATH") && text.contains("<Networking>Disable<"));

        let looks = Cell::new(0);
        let is_open = || {
            assert!(session.join("file").exists());
            looks.set(looks.get() + 1);
            looks.get() < 4
        };
        let program = harmless_program();
        prepared.run(&program, START_DELAY, is_open).unwrap();
        assert_eq!(looks.get(), 4);
        assert!(!session.exists());

        let unseen = Session::prepare(&session, &file, hostile, false).unwrap();
        unseen.run(&program, INTERVAL, || false).unwrap();
        assert!(session.join("file").exists());
        remove(&session).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "program");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn no_connection_goes_beside_the_proxy() {
        let answers = [(false, false), (true, false), (false, true), (true, true)];
        assert_eq!(
            answers.map(|(is_wanted, is_mullvad)| has_network(is_wanted, is_mullvad)),
            [false, true, false, false]
        );
    }

    #[test]
    fn nothing_is_left_when_the_sandbox_does_not_start() {
        let name = format!("brume-sandbox-failed-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let file = std::env::current_exe().unwrap();
        let session = Session::prepare(&folder, &file, Path::new("a.exe"), true).unwrap();
        let nowhere = Path::new("C:\\nowhere\\sandbox.exe");
        assert!(session.run(nowhere, INTERVAL, || false).is_err());
        assert!(!folder.exists());
        assert!(Session::prepare(&folder, Path::new("C:\\nowhere\\a"), &file, false).is_err());
        assert!(!folder.exists());
    }
}
