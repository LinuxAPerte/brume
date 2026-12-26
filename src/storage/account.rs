//! The VirusTotal account of the user: their personal key, and what was asked with it.

use std::{io, path::PathBuf};

use serde::{Deserialize, Serialize};

use super::{sealed, vault::Password};

const PURPOSE: &str = "virustotal";
/// Limits of a free account.
const PER_MINUTE: usize = 4;
const PER_DAY: u32 = 500;
const MINUTE: u64 = 60;
/// VirusTotal counts from midnight, in universal time.
const DAY: u64 = 24 * 60 * MINUTE;
/// The keys have 64 characters today.
const MAX_KEY: usize = 200;

#[derive(Default, Serialize, Deserialize)]
struct Content {
    key: Option<Password>,
    is_on: bool,
    /// Number of the day of the last request, and how many left on that day.
    day: u64,
    count: u32,
    /// Times of the last ones, in seconds since 1970.
    recent: Vec<u64>,
}

/// The key stays in the file: it is only read when a request leaves.
pub struct Account {
    path: PathBuf,
    pub has_key: bool,
    pub is_on: bool,
}

#[derive(Debug, PartialEq)]
pub enum Refusal {
    /// There is no key, or the user turned the requests off.
    Off,
    Minute,
    Day,
    /// The request could not be counted.
    Storage,
}

impl Account {
    pub fn load(path: PathBuf) -> Self {
        // Without a readable key, the user gives it again.
        let content: Content = sealed::read(&path, PURPOSE).unwrap_or_default();
        Self {
            has_key: content.key.is_some(),
            is_on: content.is_on,
            path,
        }
    }

    /// Changes the file. The requests already counted stay counted, whatever the key.
    fn change(&mut self, change: impl FnOnce(&mut Content)) -> io::Result<()> {
        let mut content = match sealed::read(&self.path, PURPOSE) {
            Err(error) if error.kind() == io::ErrorKind::InvalidData => Content::default(),
            result => result?,
        };
        change(&mut content);
        sealed::write(&self.path, PURPOSE, &content)?;
        self.has_key = content.key.is_some();
        self.is_on = content.is_on;
        Ok(())
    }

    /// Keeps a key and starts to use it. Returns false if it cannot be one.
    pub fn set_key(&mut self, key: Password) -> io::Result<bool> {
        let text = key.text();
        // It leaves in a header of the request.
        let is_valid = (1..=MAX_KEY).contains(&text.len())
            && text.bytes().all(|byte| byte.is_ascii_alphanumeric());
        if is_valid {
            self.change(|content| {
                content.key = Some(key);
                content.is_on = true;
            })?;
        }
        Ok(is_valid)
    }

    pub fn forget_key(&mut self) -> io::Result<()> {
        self.change(|content| {
            content.key = None;
            content.is_on = false;
        })
    }

    pub fn turn(&mut self, is_on: bool) -> io::Result<()> {
        self.change(|content| content.is_on = is_on && content.key.is_some())
    }

    /// Counts a request, then gives the key that it needs.
    pub fn ask(&mut self, now: u64) -> Result<Password, Refusal> {
        let mut content: Content =
            sealed::read(&self.path, PURPOSE).map_err(|_| Refusal::Storage)?;
        if !content.is_on {
            return Err(Refusal::Off);
        }
        // A clock that is set back does not give new requests.
        if now / DAY > content.day {
            content.count = 0;
        }
        content.day = now / DAY;
        for time in &mut content.recent {
            *time = now.min(*time);
        }
        content.recent.retain(|&time| now - time < MINUTE);
        let refusal = if content.count >= PER_DAY {
            Some(Refusal::Day)
        } else if content.recent.len() >= PER_MINUTE {
            Some(Refusal::Minute)
        } else {
            content.count += 1;
            content.recent.push(now);
            None
        };
        // Also after a refusal: the times that follow a clock set back count from now.
        sealed::write(&self.path, PURPOSE, &content).map_err(|_| Refusal::Storage)?;
        refusal.map_or(content.key.ok_or(Refusal::Off), Err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: u64 = 20_000 * DAY + DAY / 2;

    fn account(name: &str) -> Account {
        let name = format!("brume-account-{name}-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_file(&path);
        Account::load(path)
    }

    fn key(text: &str) -> Password {
        Password::new(text.to_owned())
    }

    #[test]
    #[cfg_attr(
        not(windows),
        ignore = "Linux has no safe place for the key yet: nothing is written"
    )]
    fn nothing_is_asked_without_a_key_or_when_it_is_off() {
        let mut account = account("off");
        assert!(!account.is_on);
        assert_eq!(account.ask(NOON).err(), Some(Refusal::Off));
        account.turn(true).unwrap();
        assert!(!account.is_on);
        assert!(account.set_key(key("abc123")).unwrap());
        assert_eq!(account.ask(NOON).unwrap().text(), "abc123");
        account.turn(false).unwrap();
        assert!(account.has_key);
        assert_eq!(account.ask(NOON).err(), Some(Refusal::Off));
        account.turn(true).unwrap();
        account.forget_key().unwrap();
        assert!(!account.has_key && !account.is_on);
        assert_eq!(account.ask(NOON).err(), Some(Refusal::Off));
        std::fs::remove_file(&account.path).unwrap();
    }

    #[test]
    #[cfg_attr(
        not(windows),
        ignore = "Linux has no safe place for the key yet: nothing is written"
    )]
    fn a_key_is_a_single_word_and_is_not_readable_in_the_file() {
        let mut account = account("key");
        for text in ["", "two words", "line\r\nHost: x", "é", &"a".repeat(201)] {
            assert!(!account.set_key(key(text)).unwrap(), "{text}");
        }
        assert!(!account.path.exists());
        account.set_key(key("0123456789abcdef")).unwrap();
        let file = std::fs::read(&account.path).unwrap();
        assert!(!file.windows(8).any(|part| part == b"01234567"));
        std::fs::remove_file(&account.path).unwrap();
    }

    #[test]
    #[cfg_attr(
        not(windows),
        ignore = "Linux has no safe place for the key yet: nothing is written"
    )]
    fn the_limits_outlive_the_program_and_the_key() {
        let mut account = account("limits");
        account.set_key(key("first")).unwrap();
        for second in 0..4 {
            assert!(account.ask(NOON + second).is_ok());
        }
        assert_eq!(account.ask(NOON + 30).err(), Some(Refusal::Minute));
        account.forget_key().unwrap();
        let mut account = Account::load(account.path);
        account.set_key(key("second")).unwrap();
        assert_eq!(account.ask(NOON + 59).err(), Some(Refusal::Minute));
        // Refusals are not counted.
        assert!(account.ask(NOON + 60).is_ok());

        account.change(|content| content.count = 499).unwrap();
        assert!(account.ask(NOON + 200).is_ok());
        assert_eq!(account.ask(NOON + 400).err(), Some(Refusal::Day));
        assert!(account.ask(NOON + DAY / 2).is_ok());
        std::fs::remove_file(&account.path).unwrap();
    }

    #[test]
    #[cfg_attr(
        not(windows),
        ignore = "Linux has no safe place for the key yet: nothing is written"
    )]
    fn a_clock_that_is_set_back_gives_no_request() {
        let mut account = account("clock");
        account.set_key(key("first")).unwrap();
        for second in 0..4 {
            assert!(account.ask(NOON + second).is_ok());
        }
        assert_eq!(account.ask(NOON - DAY).err(), Some(Refusal::Minute));
        assert!(account.ask(NOON - DAY + 60).is_ok());
        account
            .change(|content| {
                content.count = 500;
                content.recent.clear();
            })
            .unwrap();
        assert_eq!(account.ask(NOON - DAY).err(), Some(Refusal::Day));
        std::fs::remove_file(&account.path).unwrap();
    }
}
