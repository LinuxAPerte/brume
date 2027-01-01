//! Fake sites, which pretend to be a bank or a mail service to steal a password. Every address is compared here, on this
//! computer: none leaves it.

use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

use url::{Host, Url};

use super::site::is_public_suffix;
use crate::{clock, storage::files::write_bytes};

/// These sites live for a few hours only.
const UPDATE_INTERVAL: Duration = Duration::from_secs(12 * 3600);

/// Names under which everyone puts pages, and that `is_public_suffix` does not know. A mistake of the list would take a day of
/// work away: one of their pages can be named, never all of them.
const SHARED: [&str; 34] = [
    "1drv.ms",
    "accounts.google.com",
    "atlassian.net",
    "bit.ly",
    "canva.com",
    "docs.google.com",
    "drive.google.com",
    "dropbox.com",
    "figma.com",
    "forms.gle",
    "forms.office.com",
    "gist.github.com",
    "github.com",
    "gitlab.com",
    "google.com",
    "linkedin.com",
    "live.com",
    "login.microsoftonline.com",
    "mail.google.com",
    "microsoft.com",
    "notion.site",
    "notion.so",
    "office.com",
    "onedrive.live.com",
    "raw.githubusercontent.com",
    "sharepoint.com",
    "sites.google.com",
    "slack.com",
    "t.co",
    "teams.microsoft.com",
    "tinyurl.com",
    "trello.com",
    "wetransfer.com",
    "zoom.us",
];

fn file(blocker: &Path) -> PathBuf {
    blocker.join("phishing.txt")
}

pub fn store(blocker: &Path, text: &str) -> io::Result<()> {
    write_bytes(&file(blocker), text.as_bytes())
}

/// Tells whether the list is missing or too old.
pub fn is_due(blocker: &Path) -> bool {
    let modified = fs::metadata(file(blocker)).and_then(|data| data.modified());
    let updated = modified
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    updated.is_none_or(|time| clock::now().abs_diff(time.as_secs()) >= UPDATE_INTERVAL.as_secs())
}

#[derive(Default)]
pub struct Phishing {
    pub is_on: bool,
    /// Every page of these hosts, and of the hosts under them.
    hosts: HashSet<Box<str>>,
    /// Pages of the other hosts, with their parameters.
    pages: HashMap<Box<str>, Vec<Box<str>>>,
    /// What the user opened in spite of the warning, until the browser is closed.
    accepted: HashSet<String>,
    /// The engine knows this list, with what the user accepted.
    pub is_told: bool,
}

impl Phishing {
    pub fn load(blocker: &Path) -> Self {
        Self::read(&fs::read_to_string(file(blocker)).unwrap_or_default())
    }

    /// `text` has one address by line, `host` or `||host/page^$all`. A line that is not one is left out.
    fn read(text: &str) -> Self {
        let mut list = Self::default();
        for line in text.lines().map(str::trim) {
            // The line `[Adblock Plus]`, unlike an address between brackets, has no `:`.
            if line.is_empty() || line.starts_with(['!', '#']) || line.contains(' ') {
                continue;
            }
            let address = line.strip_prefix("||").unwrap_or(line);
            let address = address.strip_suffix("$all").unwrap_or(address);
            let address = address.strip_suffix('^').unwrap_or(address);
            let is_page = address.contains(['/', '?']);
            let address = match address.contains("&amp;") {
                true => &address.replace("&amp;", "&"),
                false => address,
            };
            if let Some((host, page)) = plain_parts(address) {
                list.add(host, page, is_page);
            } else if let Some((host, page)) = parts(&format!("https://{address}")) {
                list.add(&host, &page, is_page);
            }
        }
        list
    }

    fn add(&mut self, host: &str, page: &str, is_page: bool) {
        if !is_page {
            if !is_shared(host) {
                self.hosts.insert(host.into());
            }
        } else if page == "/" {
            // The home page of a site is not the whole site.
        } else if let Some(pages) = self.pages.get_mut(host) {
            pages.push(page.into());
        } else {
            self.pages.insert(host.into(), vec![page.into()]);
        }
    }

    /// Takes the place of an older list. The choices of the user stay.
    pub fn replace(&mut self, list: Self) {
        (self.hosts, self.pages, self.is_told) = (list.hosts, list.pages, false);
    }

    /// Tells whether the user must be warned before this page.
    pub fn stops(&self, url: &Url) -> bool {
        self.is_on
            && self
                .name(url)
                .is_some_and(|name| !self.accepted.contains(&name))
    }

    /// The user opens this page in spite of the warning. The other fake pages of the same site still have theirs.
    pub fn accept(&mut self, url: &Url) {
        self.accepted.extend(self.name(url));
        self.is_told = false;
    }

    pub fn turn(&mut self, is_on: bool) {
        self.is_told &= self.is_on == is_on;
        self.is_on = is_on;
    }

    /// The hosts that are fake as a whole, then what the user opened in spite of the warning.
    #[cfg(windows)]
    pub fn hosts(&self) -> (Vec<&str>, Vec<&str>) {
        let hosts = self.hosts.iter().filter(|_| self.is_on);
        let accepted = self.accepted.iter().filter(|name| !name.contains('/'));
        (
            hosts.map(|host| &**host).collect(),
            accepted.map(String::as_str).collect(),
        )
    }

    /// What the list says of this address.
    fn name(&self, url: &Url) -> Option<String> {
        let (host, page) = parts(url.as_str())?;
        let has_parents = matches!(url.host(), Some(Host::Domain(_)));
        let mut host = &*host;
        loop {
            if self.hosts.contains(host) {
                return Some(host.to_owned());
            }
            let mut known = self.pages.get(host).into_iter().flatten();
            if let Some(known) = known.find(|known| is_under(&page, known)) {
                return Some(format!("{host}{known}"));
            }
            host = host.split_once('.').filter(|_| has_parents)?.1;
        }
    }
}

/// The host of an address, then its page with the parameters.
fn parts(address: &str) -> Option<(Box<str>, String)> {
    let url = Url::parse(address).ok()?;
    let host = url.host_str()?.trim_end_matches('.');
    let is_web = matches!(url.scheme(), "http" | "https");
    (is_web && host.contains(['.', ':'])).then(|| {
        let page = &url[url::Position::BeforePath..url::Position::AfterQuery];
        (host.into(), page.to_owned())
    })
}

/// The same for an address of the list without its `https://`, when it is already written as `parts` would give it back. Nearly
/// all are: reading them as addresses took most of the work of a start where nothing changed.
fn plain_parts(address: &str) -> Option<(&str, &str)> {
    let (host, page) = match address.find('/') {
        Some(end) => address.split_at(end),
        None => (address, "/"),
    };
    let is_name = |part: &str| {
        let is_plain = |byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_');
        !part.is_empty() && !part.starts_with("xn--") && part.bytes().all(is_plain)
    };
    // An address in numbers can be written in several ways, but never ends with a word.
    let ends_with_word = |(_, last): (&str, &str)| last.starts_with(|it: char| it.is_alphabetic());
    let is_plain_page = |byte: u8| byte.is_ascii_alphanumeric() || b"/-_.?=&".contains(&byte);
    let is_plain = host.rsplit_once('.').is_some_and(ends_with_word)
        && host.split('.').all(is_name)
        && page.bytes().all(is_plain_page)
        // A part made of points is a way to go up.
        && !page.contains("/.");
    is_plain.then_some((host, page))
}

fn is_shared(host: &str) -> bool {
    let name = host.strip_prefix("www.").unwrap_or(host);
    SHARED.contains(&name) || is_public_suffix(name)
}

/// Tells whether `page` is `known`, with or without something more after it. The case counts: short links that only differ by it
/// lead to different pages.
fn is_under(page: &str, known: &str) -> bool {
    page.strip_prefix(known).is_some_and(|rest| {
        rest.is_empty() || known.ends_with('/') || rest.starts_with(['/', '?', '&'])
    })
}

#[cfg(test)]
mod tests;
