//! The search for a new version, its download and its checks. The requests leave from the engine, like those of the
//! filter lists: see `src/app/updating.rs`. An address is only asked after `is_from_github` accepted it, even when a site
//! sends the request there, and nothing is offered before its signature was checked.

#[cfg(windows)]
pub mod finishing;
mod manifest;
mod receiving;
mod release;
mod request;
#[cfg(test)]
mod tests;

use std::{
    fs,
    hash::{BuildHasher, RandomState},
    path::PathBuf,
};

use semver::Version;
use serde_json::{Value, json};

use self::{
    manifest::{MANIFEST, Manifest, SIGNATURE},
    receiving::Receiving,
    release::Release,
    request::{Request, Wanted},
};
use crate::clock;

pub use release::is_from_github;
pub use request::{Fetch, Fetched, News};

/// What signs the versions given to people. `scripts/release/nouvelle-cle.ps1` made it.
#[cfg(not(feature = "update-tests"))]
const KEY: &str = include_str!("brume.pub");
/// The secret half of this one is in `tests/updates`: anybody can sign with it.
#[cfg(feature = "update-tests")]
const KEY: &str = include_str!("../../tests/updates/test.pub");

#[cfg(all(feature = "update-tests", not(debug_assertions)))]
compile_error!("a program that trusts the key of the tests must not be given to anybody");

const HOUR: u64 = 3600;
/// Longest list or manifest, in bytes. GitHub gives thirty versions, with a few files each.
const MAX_TEXT: u64 = 4_000_000;
/// Longest installer, in bytes.
const MAX_SETUP: u64 = 500_000_000;
/// GitHub needs one or two.
const MAX_MOVES: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
enum Phase {
    Idle,
    Searching,
    /// A version waits for a click.
    Found,
    Downloading,
    /// Everything is checked: the installer runs once Brume is closed.
    Ready,
}

/// Why nothing came of the last search or of the last download.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Trouble {
    Offline,
    /// GitHub gave something else than what was asked.
    Unexpected,
    Signature,
    /// The signed version is not newer than this one.
    Older,
    /// The request would leave GitHub.
    Address,
    /// The size or the fingerprint is not the signed one.
    Content,
    Storage,
}

/// A version whose signature is right.
struct Offer {
    release: Release,
    manifest: Manifest,
    /// As they were received: they are checked again before the installer runs.
    texts: [String; 2],
}

pub struct Updates {
    current: Version,
    key: &'static str,
    /// Holds what is downloaded, until the next start.
    pub folder: PathBuf,
    phase: Phase,
    offer: Option<Offer>,
    trouble: Option<Trouble>,
    request: Option<Request>,
    last_id: u32,
    /// Time of the next search, in seconds since 1970.
    next: u64,
    /// Time of the last answer of GitHub.
    checked: Option<u64>,
    /// The installer put this program there, and can replace it. Another one only shows the page of the version.
    pub can_install: bool,
    /// The user does not want to see the card before the next start.
    pub is_postponed: bool,
    /// Brume opens again once the new version is there.
    pub restarts: bool,
    /// Windows has a newer engine than the one that runs.
    pub engine_waits: bool,
}

/// The version of this program.
fn current() -> Version {
    let version = env!("CARGO_PKG_VERSION").parse();
    version.expect("Cargo only accepts a version")
}

impl Updates {
    pub fn new(folder: PathBuf) -> Self {
        #[cfg(windows)]
        finishing::erase(&folder);
        Self {
            current: current(),
            key: KEY,
            folder,
            phase: Phase::Idle,
            offer: None,
            trouble: None,
            request: None,
            last_id: 0,
            next: 0,
            checked: None,
            #[cfg(windows)]
            can_install: finishing::can_replace_this_program(),
            #[cfg(not(windows))]
            can_install: false,
            is_postponed: false,
            restarts: false,
            engine_waits: false,
        }
    }

    pub fn is_due(&self) -> bool {
        clock::now() >= self.next
    }

    pub fn is_ready(&self) -> bool {
        self.phase == Phase::Ready
    }

    /// The page of the version that was found.
    pub fn page(&self) -> Option<String> {
        let offer = self.offer.as_ref()?;
        Some(release::page(&offer.manifest.version))
    }

    /// Whether the card has something to say.
    pub fn has_news(&self) -> bool {
        self.offer.is_some()
    }

    pub fn state(&self) -> Value {
        let manifest = self.offer.as_ref().map(|offer| &offer.manifest);
        let progress = match &self.request {
            Some(Request {
                wanted: Wanted::Setup(setup),
                ..
            }) => setup.progress(),
            _ => 0,
        };
        json!({
            "phase": self.phase,
            "version": manifest.map(|manifest| &manifest.version),
            "notes": manifest.map(|manifest| &manifest.notes),
            "progress": progress,
            "trouble": self.trouble,
            "checked": self.checked,
            "canInstall": self.can_install,
        })
    }

    /// Looks for a newer version, unless something is already going on.
    pub fn search(&mut self) -> Option<Fetch> {
        if !matches!(self.phase, Phase::Idle | Phase::Found) {
            return None;
        }
        self.phase = Phase::Searching;
        self.trouble = None;
        // About once a day, and not at the same time for everybody.
        let chance = RandomState::new().hash_one(self.last_id) % (8 * HOUR);
        self.next = clock::now() + 20 * HOUR + chance;
        self.ask(&release::list(), Wanted::List, MAX_TEXT, MAX_MOVES)
    }

    /// Downloads the version that was found. The user has just asked for it.
    pub fn download(&mut self) -> Option<Fetch> {
        if self.phase != Phase::Found {
            return None;
        }
        self.trouble = None;
        let offer = self.offer.as_ref()?;
        let file = offer.manifest.setup().filter(|file| file.size <= MAX_SETUP);
        let address = file.and_then(|file| offer.release.address_of(&file.name));
        let Some((file, address)) = file.zip(address.map(str::to_owned)) else {
            return self.fail(Trouble::Unexpected);
        };
        let size = file.size;
        self.phase = Phase::Downloading;
        match Receiving::start(&self.folder, file) {
            Ok(setup) => self.ask(&address, Wanted::Setup(setup), size, MAX_MOVES),
            Err(_) => self.fail(Trouble::Storage),
        }
    }

    /// The hidden page that sends the requests goes away, and will ask again once it is back.
    pub fn hold(&mut self) {
        self.request = None;
    }

    /// Asks again what was lost with the hidden page.
    pub fn resume(&mut self) -> Option<Fetch> {
        match self.phase {
            _ if self.request.is_some() => None,
            Phase::Searching => {
                self.phase = Phase::Idle;
                self.search()
            }
            Phase::Downloading => {
                self.phase = Phase::Found;
                self.download()
            }
            _ => None,
        }
    }

    /// The hidden page will not come back.
    pub fn give_up(&mut self) {
        if matches!(self.phase, Phase::Searching | Phase::Downloading) {
            self.fail(Trouble::Offline);
        }
    }

    /// Follows an answer of the engine, and gives the next request if there is one.
    pub fn follow(&mut self, Fetched { id, news }: Fetched) -> Option<Fetch> {
        // The former ones can still speak.
        let mut request = self.request.take_if(|request| request.id == id)?;
        match news {
            News::Moved(_) if request.moves == 0 => self.fail(Trouble::Unexpected),
            News::Moved(address) => {
                self.ask(&address, request.wanted, request.limit, request.moves - 1)
            }
            News::Piece(piece) => match request.receive(&piece) {
                Ok(()) => {
                    self.request = Some(request);
                    None
                }
                Err(trouble) => self.fail(trouble),
            },
            News::Ended(200) => self.receive(request),
            News::Ended(0) => self.fail(Trouble::Offline),
            // The project is private, or has no version yet.
            News::Ended(404) if matches!(request.wanted, Wanted::List) => self.find_nothing(),
            News::Ended(_) => self.fail(Trouble::Unexpected),
        }
    }

    fn ask(&mut self, address: &str, wanted: Wanted, limit: u64, moves: u32) -> Option<Fetch> {
        if !is_from_github(address) {
            return self.fail(Trouble::Address);
        }
        self.last_id += 1;
        self.request = Some(Request {
            id: self.last_id,
            wanted,
            moves,
            limit,
            text: Vec::new(),
        });
        Some(Fetch {
            id: self.last_id,
            address: address.to_owned(),
            limit,
        })
    }

    /// Something came whole.
    fn receive(&mut self, request: Request) -> Option<Fetch> {
        if let Wanted::Setup(setup) = request.wanted {
            return self.keep(setup);
        }
        let Ok(text) = String::from_utf8(request.text) else {
            return self.fail(Trouble::Unexpected);
        };
        match request.wanted {
            Wanted::List => match release::newest(&text, &self.current) {
                Ok(Some(release)) => {
                    let address = release.address_of(MANIFEST)?.to_owned();
                    self.ask(&address, Wanted::Manifest(release), MAX_TEXT, MAX_MOVES)
                }
                Ok(None) => self.find_nothing(),
                Err(_) => self.fail(Trouble::Unexpected),
            },
            Wanted::Manifest(release) => {
                let address = release.address_of(SIGNATURE)?.to_owned();
                let wanted = Wanted::Signature(release, text);
                self.ask(&address, wanted, MAX_TEXT, MAX_MOVES)
            }
            Wanted::Signature(release, manifest) => self.offer(release, [manifest, text]),
            Wanted::Setup(_) => None,
        }
    }

    fn find_nothing(&mut self) -> Option<Fetch> {
        self.phase = Phase::Idle;
        self.offer = None;
        self.checked = Some(clock::now());
        None
    }

    fn offer(&mut self, release: Release, texts: [String; 2]) -> Option<Fetch> {
        self.find_nothing();
        let Some(manifest) = manifest::read(&texts[0], &texts[1], self.key) else {
            return self.fail(Trouble::Signature);
        };
        // The list can lie about the version, the signature cannot.
        if manifest.version <= self.current {
            return self.fail(Trouble::Older);
        }
        self.offer = Some(Offer {
            release,
            manifest,
            texts,
        });
        self.phase = Phase::Found;
        None
    }

    fn keep(&mut self, setup: Receiving) -> Option<Fetch> {
        let offer = self.offer.as_ref()?;
        let mut texts = [MANIFEST, SIGNATURE].into_iter().zip(&offer.texts);
        let is_written = setup.finish().and_then(|is_signed| {
            texts.try_for_each(|(name, text)| fs::write(self.folder.join(name), text))?;
            Ok(is_signed)
        });
        match is_written {
            Ok(true) => self.phase = Phase::Ready,
            Ok(false) => return self.fail(Trouble::Content),
            Err(_) => return self.fail(Trouble::Storage),
        }
        None
    }

    /// Brume stays as it is.
    fn fail(&mut self, trouble: Trouble) -> Option<Fetch> {
        if self.phase == Phase::Downloading {
            let _ = fs::remove_dir_all(&self.folder);
        }
        if trouble == Trouble::Offline {
            // The next hour may be better.
            self.next = 0;
        }
        self.request = None;
        self.trouble = Some(trouble);
        self.phase = match self.offer {
            Some(_) => Phase::Found,
            None => Phase::Idle,
        };
        None
    }
}
