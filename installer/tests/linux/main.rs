//! Starts the real program with the real launcher, in folders of their own.
#![cfg(target_os = "linux")]

#[path = "../../src/platform/linux/hash.rs"]
mod hash;
#[allow(dead_code)]
#[path = "../../../tests/browser/harness/waiting.rs"]
mod waiting;
mod window;
#[path = "../setup/writer.rs"]
mod writer;

use std::{
    env, fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU32, Ordering},
    thread,
    time::Duration,
};

use hash::sha256;

/// It answers what the launcher asks to Brume, writes down the style that the installer gives, or leaves a trace.
const BRUME: &[u8] = b"#!/bin/sh
case \"$1\" in
--check-box) printf yes ;;
--choose-styles) printf %s \"$2\" > \"$HOME/style\" ;;
*) touch \"$HOME/opened\" ;;
esac
";
const LAUNCHER: &str = include_str!("../../../packaging/linux/launch.sh");
const WORDS: &str = include_str!("../../../packaging/linux/words.sh");
const CHECKS: &str = include_str!("../../../packaging/linux/checks.sh");

struct Computer(PathBuf);

impl Computer {
    fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("brume 100% d'été {}-{number}", std::process::id());
        let computer = Self(env::temp_dir().join(name));
        // A new account has nothing else in its folder.
        fs::create_dir_all(&computer.0).unwrap();
        computer
    }

    fn data(&self) -> PathBuf {
        self.0.join("data")
    }

    fn program(&self) -> PathBuf {
        self.data().join("brume-app")
    }

    fn command(&self, program: &Path) -> Command {
        let path = env::join_paths([self.0.join("bin"), "/usr/bin".into(), "/bin".into()]);
        let mut command = Command::new(program);
        command
            .env_clear()
            .env("PATH", path.unwrap())
            .env("HOME", &self.0)
            .env("XDG_DATA_HOME", self.data());
        command
    }

    fn run(&self, program: &Path, arguments: &[&str]) -> Output {
        ready(|| self.command(program).args(arguments).output())
    }

    fn installer(&self) -> PathBuf {
        let launcher = LAUNCHER.replace("@WORDS@", WORDS);
        let launcher = launcher.replace("@CHECKS@", CHECKS);
        let files: &[(&str, &[u8])] = &[
            ("brume", BRUME),
            ("start.sh", launcher.as_bytes()),
            ("licenses/fonts.txt", b"fonts"),
        ];
        let program = fs::read(env!("CARGO_BIN_EXE_brume-setup")).unwrap();
        let installer = self.0.join("installer");
        write_program(&installer, &writer::installer(&program, "0.2.0", files));
        installer
    }

    fn install(&self) {
        let output = self.run(&self.installer(), &["--quiet"]);
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success() && said.is_empty(), "{said}");
        assert!(self.program().join("licenses/fonts.txt").exists() && self.entry().exists());
    }

    fn entry(&self) -> PathBuf {
        self.data().join("applications/brume.desktop")
    }

    /// As the menu does. The data of the user and what is not from Brume have to stay.
    fn uninstall(&self) {
        fs::create_dir_all(self.data().join("Brume")).unwrap();
        fs::write(self.data().join("Brume/settings.json"), "{}").unwrap();
        fs::write(self.program().join("note.txt"), "from the user").unwrap();
        let launcher = self.program().join("start.sh");
        let output = self.run(&launcher, &["--uninstall", "--quiet"]);
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{said}");
        assert_eq!(names(&self.program()), ["note.txt"]);
        assert!(!self.entry().exists());
        assert!(self.data().join("Brume/settings.json").exists());
    }
}

impl Drop for Computer {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Linux starts no program that is still being written, and another test can hold it for a moment.
fn ready<T>(start: impl Fn() -> io::Result<T>) -> T {
    loop {
        match start() {
            Err(error) if error.kind() == io::ErrorKind::ExecutableFileBusy => {
                thread::sleep(Duration::from_millis(5));
            }
            result => return result.unwrap(),
        }
    }
}

fn write_program(path: &Path, content: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).unwrap().flatten();
    let mut names: Vec<_> = entries
        .map(|entry| entry.file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn what_is_installed_starts_and_uninstalls_itself() {
    let computer = Computer::new();
    computer.install();
    let output = computer.run(&computer.program().join("start.sh"), &["--check"]);
    assert!(output.status.success(), "{output:?}");
    computer.uninstall();
}

#[test]
fn brume_can_be_uninstalled_once_the_libraries_of_the_window_are_gone() {
    let computer = Computer::new();
    computer.install();
    let answer = b"#!/bin/sh\necho 'libgtk-4.so.1 => not found'\n";
    write_program(&computer.0.join("bin/ldd"), answer);
    // It could not start.
    fs::write(computer.program().join("uninstall"), "").unwrap();
    computer.uninstall();
}
