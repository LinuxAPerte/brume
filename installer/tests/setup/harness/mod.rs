//! What the tests need to start the program and to look at what it did.

mod capture;
mod dialog;
mod process;

use std::{
    env, fs,
    path::{Path, PathBuf},
    process as this_process,
    sync::atomic::{AtomicU32, Ordering},
    thread,
    time::{Duration, Instant},
};

pub use process::{Desktop, Process};

use crate::{
    registry::{Registry, Value},
    writer,
};

/// The program without any file at its end. Started with an unknown option, it shows a dialog and
/// waits: it also plays the part of Brume.
pub const PROGRAM: &str = env!("CARGO_BIN_EXE_brume-setup");

#[track_caller]
pub fn wait_until(what: &str, mut is_done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(40);
    while !is_done() {
        assert!(Instant::now() < deadline, "too long before: {what}");
        thread::sleep(Duration::from_millis(25));
    }
}

/// A computer of its own: its folders, its registry and its screen. Its path has spaces and accents.
pub struct Computer {
    root: PathBuf,
    pub desktop: Desktop,
}

impl Computer {
    pub fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("brume setup & été 100% {}-{count}", this_process::id());
        let root = env::temp_dir().join(name);
        for folder in ["Downloads", "Temp", "Places/Local"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        Self {
            root,
            desktop: Desktop::new(),
        }
    }

    /// Folder given to the option `--places`.
    pub fn places(&self) -> PathBuf {
        self.root.join("Places")
    }

    pub fn program(&self) -> PathBuf {
        self.places().join("Local/Programs/Brume")
    }

    pub fn data(&self) -> PathBuf {
        self.places().join("Local/Brume")
    }

    pub fn start_menu(&self) -> PathBuf {
        self.places().join("Start menu/Brume.lnk")
    }

    pub fn desktop_shortcut(&self) -> PathBuf {
        self.places().join("Desktop/Brume.lnk")
    }

    pub fn add_data(&self) {
        fs::create_dir_all(self.data().join("engine")).unwrap();
        fs::write(self.data().join("bookmarks.json"), "[]").unwrap();
        fs::write(self.data().join("engine/Cookies"), "cookies").unwrap();
    }

    /// Writes an installer in the downloads, for a Brume that is only a dialog.
    pub fn download(&self, version: &str) -> PathBuf {
        let program = fs::read(PROGRAM).unwrap();
        let files = [
            ("brume.exe", &program[..]),
            ("LICENSE", version.as_bytes()),
            ("licenses/rust-crates.txt", b"MIT"),
        ];
        self.save(&writer::installer(&program, version, &files))
    }

    /// Writes an installer of the real Brume, which must have been built: `cargo test --workspace` does it first.
    pub fn download_brume(&self, version: &str) -> PathBuf {
        let brume = Path::new(PROGRAM).with_file_name("brume.exe");
        let brume = fs::read(brume).expect("Brume is built next to its installer");
        let files = [("brume.exe", &brume[..]), ("LICENSE", version.as_bytes())];
        self.save(&writer::installer(
            &fs::read(PROGRAM).unwrap(),
            version,
            &files,
        ))
    }

    pub fn save(&self, content: &[u8]) -> PathBuf {
        let path = self.root.join("Downloads/brume setup.exe");
        fs::write(&path, content).unwrap();
        path
    }

    /// Starts a program with the places of this computer.
    pub fn start(&self, program: &Path, options: &[&str]) -> Process {
        let line = format!(
            "\"{}\" --places \"{}\" {}",
            program.display(),
            self.places().display(),
            options.join(" ")
        );
        self.run_line(&line, &self.root)
    }

    /// Starts a command line as it is, from this folder.
    pub fn run_line(&self, line: &str, folder: &Path) -> Process {
        Process::start(&self.desktop, line, folder, &self.root.join("Temp"))
    }

    /// Everything that is on the disk after the program: folders end with a slash.
    pub fn left(&self) -> Vec<String> {
        let mut left = Vec::new();
        for folder in ["Places", "Temp"] {
            list(&self.root.join(folder), folder, &mut left);
        }
        left.retain(|path| !path.starts_with("Places/registry.hiv"));
        left.sort();
        left
    }

    /// Reads a text of the entry of Brume in the registry of this computer.
    pub fn registered(&self, name: &'static str) -> Option<String> {
        const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Brume";
        let registry = Registry::File(self.places().join("registry.hiv"));
        match registry.read(KEY, &[name]).unwrap().pop() {
            Some((_, Value::Text(text))) => Some(text),
            _ => None,
        }
    }
}

impl Drop for Computer {
    fn drop(&mut self) {
        // A program that has just ended can still hold the folder where it was started.
        for _ in 0..100 {
            if fs::remove_dir_all(&self.root).is_ok() {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
}

fn list(folder: &Path, name: &str, found: &mut Vec<String>) {
    for entry in fs::read_dir(folder).unwrap().flatten() {
        let name = format!("{name}/{}", entry.file_name().to_string_lossy());
        if entry.file_type().unwrap().is_dir() {
            list(&entry.path(), &name, found);
            found.push(format!("{name}/"));
        } else {
            found.push(name);
        }
    }
}
