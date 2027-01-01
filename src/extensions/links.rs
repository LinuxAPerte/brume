//! The pages of the stores, and the addresses where they give an extension and its last version.

#[cfg(test)]
mod tests;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use serde_json::Value;
use url::Url;

use super::numbers;
use crate::privacy::site::belongs_to;

/// SHA-256 of a public key, in hexadecimal.
pub type KeyHash = &'static str;

/// Without the stores, an extension only comes from a file that the user has, and nothing is asked of anybody.
pub const ARE_ASKED: bool = cfg!(all(windows, feature = "extension-stores"));

/// All that Brume knows of the stores. One can be taken out here, and nowhere else.
const STORES: &[Store] = &[
    Store {
        name: "chrome",
        pages: &[
            "chromewebstore.google.com/detail",
            "chromewebstore.google.com/u/*/detail",
            "chrome.google.com/webstore/detail",
        ],
        search: Some("https://chromewebstore.google.com/search/{id}"),
        servers: &[
            "https://clients2.google.com",
            "https://clients2.googleusercontent.com",
        ],
        file: "https://clients2.google.com/service/update2/crx?response=redirect&acceptformat=crx3&prodversion={browser}&x=id%3D{id}%26installsource%3Dondemand%26uc",
        latest: "https://clients2.google.com/service/update2/crx?response=updatecheck&acceptformat=crx3&prodversion={browser}&x=id%3D{id}%26v%3D0.0.0.0%26uc",
        // Also in `components/crx_file/crx_verifier.cc` of Chromium.
        files: signed_with("61f7f2a6bfcf74cd0bc1fe2497cc9b04254c658f79f2145392867ea8366367cf"),
    },
    Store {
        name: "edge",
        pages: &[
            "microsoftedge.microsoft.com/addons/detail",
            "microsoftedge.microsoft.com/*/addons/detail",
        ],
        search: None,
        // The certificate of the second ones does not carry their name. The signature protects the file.
        servers: &[
            "https://edge.microsoft.com",
            "http://delivery.mp.microsoft.com",
        ],
        file: "https://edge.microsoft.com/extensionwebstorebase/v1/crx?response=redirect&acceptformat=crx3&prodversion={browser}&x=id%3D{id}%26installsource%3Dondemand%26uc",
        latest: "https://edge.microsoft.com/extensionwebstorebase/v1/crx?response=updatecheck&acceptformat=crx3&prodversion={browser}&x=id%3D{id}%26v%3D0.0.0.0%26uc",
        // Read in five of its files: Microsoft does not publish it.
        files: signed_with("675bd8eddd385020177ccfeda25103895799fe41eca5c94e61dc13df359da1dc"),
    },
    Store {
        name: "firefox",
        pages: &[
            "addons.mozilla.org/addon",
            "addons.mozilla.org/*/addon",
            "addons.mozilla.org/*/*/addon",
        ],
        search: None,
        servers: &["https://addons.mozilla.org"],
        file: "https://addons.mozilla.org/firefox/downloads/latest/{id}/latest.xpi",
        latest: "https://addons.mozilla.org/api/v5/addons/addon/{id}/",
        files: Files::Xpi,
    },
];

#[cfg(not(feature = "update-tests"))]
const fn signed_with(key: KeyHash) -> Files {
    Files::Crx(key)
}

/// Every store has the key of `tests/extensions`, that everybody knows. `src/updates/mod.rs` refuses to make a program for
/// people this way.
#[cfg(feature = "update-tests")]
const fn signed_with(_: KeyHash) -> Files {
    Files::Crx("063f681661dd6d76625c8b623318f8a673a34ec03d97c2c2f6e49e4be89f5a63")
}

/// What a name can keep as it is in an address.
pub(super) const PLAIN: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.');
const LONGEST_NAME: usize = 100;

#[derive(Debug)]
struct Store {
    name: &'static str,
    /// What comes before the name of the extension and its identifier. `*` is any part.
    pages: &'static [&'static str],
    /// Where its extensions are searched by name.
    search: Option<&'static str>,
    /// Those that give its files, with their subdomains. All of them can be asked with HTTPS, and only those written with
    /// `http` without it.
    servers: &'static [&'static str],
    file: &'static str,
    latest: &'static str,
    files: Files,
}

#[derive(Debug)]
enum Files {
    /// Every file has a signature made with this key.
    Crx(KeyHash),
    /// Brume does not check the signatures of Mozilla: [`super::package::from_store`] refuses these files.
    Xpi,
}

/// An extension of a store.
#[derive(Debug, Clone)]
pub struct Link {
    store: &'static Store,
    id: String,
}

/// The one that the user can add with this address. Never any without the stores.
pub fn offered(text: &str) -> Option<Link> {
    if ARE_ASKED { find(text) } else { None }
}

/// The extension whose page in a store has this address.
pub fn find(text: &str) -> Option<Link> {
    let url = Url::parse(text.trim()).ok()?;
    if url.scheme() != "https" || !is_plain(&url) {
        return None;
    }
    let parts: Vec<&str> = std::iter::once(url.host_str()?)
        .chain(url.path_segments()?.filter(|part| !part.is_empty()))
        .collect();
    STORES.iter().find_map(|store| {
        let mut ends = store.pages.iter().filter_map(|page| after(page, &parts));
        let id = ends.find_map(|end| store.id(end))?;
        Some(Link { store, id })
    })
}

/// Without a port, a user name or a password.
fn is_plain(url: &Url) -> bool {
    url.port().is_none() && url.username().is_empty() && url.password().is_none()
}

fn after<'a>(page: &str, parts: &'a [&'a str]) -> Option<&'a [&'a str]> {
    let wanted: Vec<&str> = page.split('/').collect();
    let (start, end) = parts.split_at_checked(wanted.len())?;
    let is_page = |(wanted, part): (&&str, &&str)| *wanted == "*" || wanted == part;
    wanted.iter().zip(start).all(is_page).then_some(end)
}

impl Store {
    fn id(&self, end: &[&str]) -> Option<String> {
        match self.files {
            // `detail/<name>/<id>` or `detail/<id>`, and sometimes `/reviews` after that.
            Files::Crx(_) => {
                let mut last_first = end.iter().take(2).rev();
                last_first.find(|part| is_id(part)).map(|id| id.to_string())
            }
            // A name, a number, or something like `name@author.example`.
            Files::Xpi => {
                let name = percent_decode_str(end.first()?).decode_utf8().ok()?;
                let is_known = |it: char| it.is_alphanumeric() || "-_.@~+{}".contains(it);
                (name.chars().all(is_known)
                    && name.chars().any(char::is_alphanumeric)
                    && name.chars().count() <= LONGEST_NAME)
                    .then(|| name.into_owned())
            }
        }
    }
}

fn is_id(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|byte| matches!(byte, b'a'..=b'p'))
}

impl Link {
    /// The link of an extension that was added before. `None` when Brume no longer knows its store.
    pub fn known(store: &str, id: &str) -> Option<Self> {
        let store = STORES.iter().find(|it| it.name == store)?;
        let id = store.id(&[id])?;
        Some(Self { store, id })
    }

    pub fn store(&self) -> &'static str {
        self.store.name
    }

    /// The identifier, or the name that Firefox gives.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Where the file is. The store answers with another address, which is not encrypted for Edge.
    pub fn file(&self, engine: &str) -> String {
        self.ask(self.store.file, engine)
    }

    /// Where the number of the last version is. [`Self::read_latest`] reads the answer.
    pub fn latest(&self, engine: &str) -> String {
        self.ask(self.store.latest, engine)
    }

    /// A store gives nothing to an engine older than the one that the extension asks for. It already knows this first number:
    /// the engine says it in every request.
    fn ask(&self, address: &str, engine: &str) -> String {
        let engine = engine.split('.').next().unwrap_or_default();
        self.fill(address)
            .replace("{browser}", &format!("{engine}.0.0.0"))
    }

    fn fill(&self, address: &str) -> String {
        let id = utf8_percent_encode(&self.id, PLAIN).to_string();
        address.replace("{id}", &id)
    }

    /// Tells whether a request for this extension can go to this address, which a store may have given.
    pub fn may_ask(&self, url: &Url) -> bool {
        let is_one = |server: &&str| {
            let (scheme, name) = server.split_once("://").unwrap_or_default();
            (url.scheme() == "https" || url.scheme() == scheme)
                && url.host_str().is_some_and(|host| belongs_to(host, name))
        };
        is_plain(url) && self.store.servers.iter().any(is_one)
    }

    /// For an extension of Firefox, which Brume can rarely add: where to search the same one in another store.
    pub fn elsewhere(&self) -> Option<String> {
        match self.store.files {
            Files::Crx(_) => None,
            Files::Xpi => STORES
                .iter()
                .find_map(|it| it.search)
                .map(|it| self.fill(it)),
        }
    }

    /// The last version, for [`super::is_newer`]. `None` too when the store no longer has the extension.
    pub fn read_latest(&self, answer: &[u8]) -> Option<String> {
        let version = match self.store.files {
            Files::Crx(_) => version_in_xml(str::from_utf8(answer).ok()?, &self.id)?.to_owned(),
            Files::Xpi => {
                let answer: Value = serde_json::from_slice(answer).ok()?;
                answer["current_version"]["version"].as_str()?.to_owned()
            }
        };
        numbers(&version).map(|_| version)
    }

    /// The key that signs all the files of the store, if Brume knows how to check them.
    pub(super) fn key(&self) -> Option<KeyHash> {
        match self.store.files {
            Files::Crx(key) => Some(key),
            Files::Xpi => None,
        }
    }
}

/// `<app appid="…"><updatecheck version="…"/></app>`, for this identifier only.
fn version_in_xml<'a>(answer: &'a str, id: &str) -> Option<&'a str> {
    let mut tags = answer.split('<').skip(1);
    tags.find(|tag| is_tag(tag, "app") && attribute(tag, "appid") == Some(id))?;
    let mut inside = tags.take_while(|tag| !tag.starts_with("/app") && !is_tag(tag, "app"));
    let check = inside.find(|tag| is_tag(tag, "updatecheck"))?;
    attribute(check, "version")
}

fn is_tag(tag: &str, name: &str) -> bool {
    tag.strip_prefix(name)
        .is_some_and(|rest| rest.starts_with(char::is_whitespace))
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag.split_once(char::is_whitespace)?.1;
    loop {
        let (found, after) = rest.split_once('=')?;
        let quote = after.chars().next().filter(|it| matches!(it, '"' | '\''))?;
        let (value, next) = after[1..].split_once(quote)?;
        if found.trim() == name {
            return Some(value);
        }
        rest = next;
    }
}
