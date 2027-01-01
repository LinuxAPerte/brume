//! Data brought from another browser. Nothing is ever written in its folders.

mod browsers;
mod chromium;
mod cookie_rules;
pub mod extensions;
mod firefox;
pub mod journal;
pub mod passwords;
mod preview;
mod snapshot;

use std::{
    io,
    path::{Path, PathBuf},
};

pub use browsers::{Browser, Roots, Source, find};
pub use preview::Preview;
use snapshot::Snapshot;

use crate::storage::{
    limits::{self, Budget},
    sqlite::Value,
};

/// Why the data of a browser could not be read.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReadError {
    /// The browser is open and does not share its files.
    Busy,
    Damaged,
}

/// A text that can be missing. `None` for anything else, which makes no sense.
fn optional(value: &Value) -> Option<Option<&str>> {
    match value {
        Value::Null => Some(None),
        value => value.text().map(Some),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
    /// Names separated by `/`.
    pub folder: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Visit {
    pub url: String,
    pub title: String,
    pub count: u32,
    /// Seconds since 1970.
    pub last: i64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SameSite {
    None,
    Lax,
    Strict,
}

#[derive(Clone, PartialEq)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    /// Starts with a point when the subdomains receive it too.
    pub host: String,
    pub path: String,
    /// Seconds since 1970.
    pub expires: i64,
    pub is_secure: bool,
    pub is_http_only: bool,
    pub same_site: SameSite,
}

/// Everything that a browser gives.
#[derive(Default)]
pub struct Found {
    pub bookmarks: Vec<Bookmark>,
    /// Some of them were in the bar of the other browser.
    pub has_bar: bool,
    pub visits: Vec<Visit>,
    /// `None` when the browser protects them.
    pub cookies: Option<Vec<Cookie>>,
    pub extensions: Vec<extensions::Extension>,
}

/// Bookmarks found in a file. Every browser goes through here, so none can give more than the limits.
struct Shelf<'a> {
    found: Vec<Bookmark>,
    budget: &'a mut Budget,
}

impl Shelf<'_> {
    fn add(&mut self, title: &str, url: &str, folder: &str) -> io::Result<()> {
        if url.len() > limits::ADDRESS {
            return Ok(());
        }
        let title = limits::name(title);
        let texts = [title.len(), url.len(), folder.len()];
        let bookmark = Bookmark {
            title: title.to_owned(),
            url: url.to_owned(),
            folder: folder.to_owned(),
        };
        self.found.push(self.budget.keep(bookmark, &texts)?);
        Ok(())
    }
}

/// The page of a line of the history, or nothing if it makes no sense.
fn visit([url, title, count, hidden]: [&Value; 4], last: i64) -> Option<Visit> {
    let count = count.integer().filter(|count| *count > 0)?;
    (hidden.integer() == Some(0)).then_some(())?;
    Some(Visit {
        url: url
            .text()
            .filter(|url| url.len() <= limits::ADDRESS)?
            .into(),
        title: limits::name(optional(title)?.unwrap_or_default()).into(),
        count: count.try_into().ok()?,
        last,
    })
}

fn keep_visit(budget: &mut Budget, visit: Visit) -> io::Result<Visit> {
    let texts = [visit.url.len(), visit.title.len()];
    budget.keep(visit, &texts)
}

/// Reads a browser on copies made in `folder`, which is deleted at the end.
pub fn read(source: &Source, folder: PathBuf, now: i64) -> Result<Found, ReadError> {
    let copies = Snapshot::new(folder)?;
    match source.browser {
        Browser::Firefox => firefox::read(&source.folder, &copies, now),
        Browser::Chrome | Browser::Edge | Browser::Brave => chromium::read(&source.folder, &copies),
    }
}

/// Deletes the copies of a reading that was interrupted.
pub fn forget_copies(folder: &Path) {
    // The next reading does it again, and stops if it fails.
    let _ = snapshot::remove(folder);
}

#[cfg(test)]
mod attack;
#[cfg(test)]
mod tests;
