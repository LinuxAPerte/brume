//! What stays from one session of the desktop to the next: its keyring, its files, and nothing else.

use std::{fs, process::Command, thread};

use serde_json::Value;

use super::{Desk, GESTURE};

/// Opens the keyring of the desktop as a session does, then runs the program that follows.
pub(super) const WITH_KEYRING: &str =
    "printf test | gnome-keyring-daemon --unlock --components=secrets > /dev/null; exec \"$@\"";

impl Desk {
    /// On a desktop whose keyring is open.
    pub fn start_with_keyring(options: &[&str], settings: &Value, address: &str) -> Self {
        let mut desk = Self::prepare(options, settings, "", "");
        desk.has_keyring = true;
        desk.launch_brume(None, address);
        desk
    }

    /// The next session has the same keyring, but nobody opens it.
    pub fn lock_keyring(&mut self, is_locked: bool) {
        self.has_keyring = !is_locked;
    }

    /// Brume and its engine stop at once, as when the computer does, then start again.
    pub fn start_after_a_sudden_stop(&mut self, address: &str) {
        self.kill();
        self.launch_brume(None, address);
    }

    /// Brume and its engine stop at once, as when the computer does.
    pub fn kill(&mut self) {
        let mut session = self.programs.pop().unwrap();
        let mut family = vec![session.id()];
        let mut next = 0;
        while let Some(process) = family.get(next) {
            next += 1;
            let threads = fs::read_dir(format!("/proc/{process}/task"));
            let children = threads.into_iter().flatten().flatten().map(|thread| {
                fs::read_to_string(thread.path().join("children")).unwrap_or_default()
            });
            let children: Vec<_> = children.collect();
            let children = children.iter().flat_map(|list| list.split_whitespace());
            family.extend(children.filter_map(|child| child.parse::<u32>().ok()));
        }
        let mut command = Command::new("kill");
        command.args(["-s", "KILL"]);
        let _ = command.args(family.iter().map(u32::to_string)).status();
        let _ = session.wait();
        // The file of the only start says which program is open.
        thread::sleep(GESTURE);
    }

    /// Whether Brume has this file in its folder.
    pub fn has(&self, name: &str) -> bool {
        self.folder.join("data").join(name).exists()
    }

    /// The files of the user that hold these words, on the whole desktop: the folder of Brume is only one of them.
    pub fn holders_of(&self, words: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut waiting = vec![self.folder.clone()];
        while let Some(folder) = waiting.pop() {
            for file in fs::read_dir(folder).into_iter().flatten().flatten() {
                let kind = file.file_type().unwrap();
                if kind.is_dir() {
                    waiting.push(file.path());
                } else if kind.is_file() && !file.file_name().to_string_lossy().starts_with("Xvfb")
                {
                    let content = fs::read(file.path()).unwrap_or_default();
                    let mut parts = content.windows(words.len());
                    if parts.any(|part| part == words.as_bytes()) {
                        found.push(file.path().display().to_string());
                    }
                }
            }
        }
        found
    }
}
