//! Starts, drives and closes the browsers of this machine in the same way.
#![allow(unsafe_code)]

pub mod cookies;
#[path = "../../tests/browser/harness/devtools.rs"]
#[allow(dead_code)]
mod devtools;
mod firefox;
mod picture;
#[path = "../../tests/browser/harness/process.rs"]
#[allow(dead_code)]
mod process;
pub mod session;
pub mod tabs;
#[path = "../../tests/browser/harness/waiting.rs"]
mod waiting;
#[path = "../../tests/browser/harness/window.rs"]
#[allow(dead_code)]
mod window;

use std::{
    env, fs,
    net::{Ipv4Addr, TcpListener},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    thread,
    time::Duration,
};

use serde_json::Value;

use process::{Desktop, Process};
pub use session::Session;
pub use waiting::wait_for;
use waiting::wait_until;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Brume,
    Edge,
    Brave,
    Firefox,
}

pub struct Browser {
    pub name: String,
    kind: Kind,
    program: PathBuf,
    profile: PathBuf,
    /// Options added to those that every measure needs.
    pub more: String,
}

impl Browser {
    /// `None` when this browser is not installed.
    pub fn new(kind: Kind, folder: &Path) -> Option<Self> {
        let (name, program) = match kind {
            Kind::Brume => ("Brume", Some(PathBuf::from(env!("CARGO_BIN_EXE_brume")))),
            Kind::Edge => ("Edge", installed(r"Microsoft\Edge\Application\msedge.exe")),
            Kind::Brave => (
                "Brave",
                installed(r"BraveSoftware\Brave-Browser\Application\brave.exe"),
            ),
            Kind::Firefox => ("Firefox", firefox::program()),
        };
        Some(Self::with(name, kind, program?, folder))
    }

    /// Another build of Brume, to compare them.
    pub fn other_brume(name: &str, program: PathBuf, folder: &Path) -> Self {
        Self::with(name, Kind::Brume, program, folder)
    }

    fn with(name: &str, kind: Kind, program: PathBuf, folder: &Path) -> Self {
        let profile = folder.join(name);
        fs::create_dir_all(&profile).expect("the profile can be created");
        if kind == Kind::Firefox {
            firefox::write_preferences(&profile);
        }
        Self {
            name: name.to_owned(),
            kind,
            program,
            profile,
            more: String::new(),
        }
    }

    /// Does what only the first start does, and returns the version of the engine.
    pub fn prepare(&self, address: &str) -> String {
        let session = self.start(Some(address), true);
        if self.kind == Kind::Brume {
            // As for everybody, the pages are filtered with the real lists.
            session.wait_for_brume(
                "the filter lists are ready",
                // A build made for a measure can do without the blocker.
                "state.blocker?.phase === 'failed' || state.blocker?.phase === 'ready'
                    && state.blocker.updated !== null && !state.blocker.updating",
            );
        }
        let version = session.version();
        thread::sleep(Duration::from_secs(20));
        session.close();
        version
    }

    /// `is_driven` opens the port that lets the pages be read.
    pub fn start(&self, address: Option<&str>, is_driven: bool) -> Session<'_> {
        self.start_so(address, is_driven, "")
    }

    /// Adds options for this time only.
    pub fn start_with(&self, options: &str, address: &str) -> Session<'_> {
        self.start_so(Some(address), true, options)
    }

    pub fn is_brume(&self) -> bool {
        self.kind == Kind::Brume
    }

    pub fn start_so(&self, address: Option<&str>, is_driven: bool, options: &str) -> Session<'_> {
        let port = is_driven.then(free_port);
        let desktop = Desktop::new();
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed).to_string();
        let command = self.command(address, port) + options;
        let command = command.replace("{count}", &count);
        let process = Process::run(&desktop, &command, &self.profile.with_extension("txt"));
        Session {
            browser: self,
            port,
            process,
            desktop,
        }
    }

    /// On a desktop that is not shown, Firefox never puts another tab in front.
    pub fn shows_new_tabs(&self) -> bool {
        self.kind != Kind::Firefox
    }

    fn command(&self, address: Option<&str>, port: Option<u16>) -> String {
        let (program, profile) = (self.program.display(), self.profile.display());
        let mut command = match self.kind {
            Kind::Brume => {
                format!("\"{program}\" --data-dir \"{profile}\" --browsers-dir \"{profile}\\none\"")
            }
            // The new profile stays apart from the account of Windows.
            Kind::Edge => format!(
                "\"{program}\" --user-data-dir=\"{profile}\" --no-first-run \
                 --no-default-browser-check --disable-sync --allow-browser-signin=false --mute-audio"
            ),
            Kind::Brave => format!(
                "\"{program}\" --user-data-dir=\"{profile}\" --no-first-run \
                 --no-default-browser-check --mute-audio"
            ),
            Kind::Firefox => format!("\"{program}\" --profile \"{profile}\""),
        };
        if let Some(port) = port {
            command.push_str(&match self.kind {
                Kind::Edge | Kind::Brave => format!(" --remote-debugging-port={port}"),
                Kind::Brume | Kind::Firefox => format!(" --remote-debugging-port {port}"),
            });
        }
        command.push_str(&self.more);
        if let Some(address) = address {
            command.push_str(&format!(" {address}"));
        }
        command
    }
}

fn installed(path: &str) -> Option<PathBuf> {
    let folders = ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"];
    let mut programs = folders
        .iter()
        .filter_map(env::var_os)
        .map(|folder| PathBuf::from(folder).join(path));
    programs.find(|path| path.exists())
}

fn free_port() -> u16 {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port is free");
    listener.local_addr().expect("the port is known").port()
}

/// Text of an answer of the engine.
fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}
