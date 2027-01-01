//! What is asked of the stores: the file of an extension that the user adds, and once a day the newer versions of those
//! that are there. The requests leave from the hidden page of the blocker, and so through Mullvad when it is on.

use std::{mem, thread};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;
use url::Url;

use super::{
    App,
    adding::{Adding, check, refusal, write},
};
use crate::{
    clock,
    extensions::{
        is_newer,
        links::{self, Link},
        package::{self, Origin},
        rights::Details,
    },
    updates::{Fetch, Fetched, News},
};

/// The requests of `updates` have the numbers under this one.
pub const FIRST_REQUEST: u32 = 1 << 31;
const MAX_MOVES: u32 = 4;
const DAY: u64 = 24 * 60 * 60;
/// Longest answer that gives the number of a version.
const LONGEST_VERSION: usize = 200_000;

pub struct Request {
    number: u32,
    link: Link,
    wanted: Wanted,
    moves: u32,
    content: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wanted {
    /// The user waits for this file.
    File,
    LastVersion,
    /// The file of a newer version, that nobody waits for.
    Update,
}

impl Wanted {
    fn limit(self) -> usize {
        match self {
            Self::File | Self::Update => package::LARGEST,
            Self::LastVersion => LONGEST_VERSION,
        }
    }
}

impl App {
    pub(super) fn ask_store(&mut self, link: Link, address: &str, wanted: Wanted, moves: u32) {
        let may_ask = links::ARE_ASKED && Url::parse(address).is_ok_and(|url| link.may_ask(&url));
        let can_ask = self.blocker.can_ask();
        if !may_ask || self.options.is_demo || can_ask.is_none() {
            return self.store_failed(wanted, "offline");
        }
        let number = self.extensions.next_request();
        if can_ask == Some(false) {
            // Brume has just been opened, or its lists change: the user only waits a little more.
            if wanted == Wanted::File {
                self.extensions.adding = Some(Adding::Fetching(number));
                self.extensions.late = Some((number, link));
            }
            return;
        }
        let mut message = json!(Fetch {
            id: number,
            address: address.to_owned(),
            limit: wanted.limit() as u64,
        });
        message["op"] = "fetch".into();
        self.blocker.ask(&message, None);
        if wanted == Wanted::File {
            self.extensions.adding = Some(Adding::Fetching(number));
        }
        self.extensions.requests.push(Request {
            number,
            link,
            wanted,
            moves,
            content: Vec::new(),
        });
    }

    /// What the user asked for before the hidden page of the blocker could leave with it.
    pub(in crate::app) fn ask_late_store(&mut self) {
        if let Some((number, link)) = self.extensions.late.take()
            && matches!(self.extensions.adding, Some(Adding::Fetching(wanted)) if wanted == number)
        {
            self.fetch_extension(link);
        }
    }

    /// Nobody hears of an update that did not come: it is asked for again the next day.
    fn store_failed(&mut self, wanted: Wanted, code: &str) {
        if wanted == Wanted::File {
            self.refuse_extension(refusal(code));
        }
    }

    pub(in crate::app) fn store_answered(&mut self, Fetched { id, news }: Fetched) {
        let requests = &mut self.extensions.requests;
        let Some(place) = requests.iter().position(|request| request.number == id) else {
            return;
        };
        let request = &mut requests[place];
        let wanted = request.wanted;
        // The user closed the card.
        let is_expected = wanted != Wanted::File
            || matches!(self.extensions.adding, Some(Adding::Fetching(number)) if number == id);
        if let (News::Piece(piece), true) = (&news, is_expected)
            && let Ok(piece) = STANDARD.decode(piece)
            && request.content.len() + piece.len() <= wanted.limit()
        {
            return request.content.extend(piece);
        }
        let request = requests.remove(place);
        match news {
            _ if !is_expected => {}
            News::Moved(address) if request.moves > 0 => {
                self.ask_store(request.link, &address, wanted, request.moves - 1);
            }
            News::Ended(200) => self.receive(request),
            News::Ended(0) => self.store_failed(wanted, "offline"),
            News::Piece(_) => self.store_failed(wanted, "too-big"),
            News::Moved(_) | News::Ended(_) => self.store_failed(wanted, "missing"),
        }
    }

    fn receive(&mut self, request: Request) {
        let Request { link, content, .. } = request;
        match request.wanted {
            Wanted::File => self.check_extension(move || package::from_store(content, &link)),
            Wanted::Update => self.prepare_update(link, content),
            Wanted::LastVersion => {
                let version = link.read_latest(&content);
                let known = self.extension(link.id());
                if let (Some(version), Some(known)) = (version, known)
                    && is_newer(&version, &known.version)
                    && known.waiting.as_ref() != Some(&version)
                {
                    let address = link.file(&self.engine.version());
                    self.ask_store(link, &address, Wanted::Update, MAX_MOVES);
                }
            }
        }
    }

    pub(super) fn fetch_extension(&mut self, link: Link) {
        let address = link.file(&self.engine.version());
        self.ask_store(link, &address, Wanted::File, MAX_MOVES);
    }

    /// The store that signed the extension of this identifier, when it can be asked for another version.
    pub(super) fn store_link(&self, id: &str) -> Option<Link> {
        match &self.extensions.known.details(id)?.source {
            Origin::Store(store) if links::ARE_ASKED => Link::known(store, id),
            _ => None,
        }
    }

    /// A store learns which extensions are there, with what any request tells. Nothing is asked without any.
    pub(in crate::app) fn update_extensions_if_due(&mut self) {
        let now = clock::now();
        // A clock that went back does not stop the updates.
        let is_recent = now.abs_diff(self.settings.extensions_checked) < DAY;
        let chosen = self.settings.extensions.iter().filter(|one| one.is_on);
        let links: Vec<_> = chosen.filter_map(|one| self.store_link(&one.id)).collect();
        if !self.settings.extension_updates || is_recent || links.is_empty() {
            return;
        }
        self.settings.extensions_checked = now;
        self.save_settings();
        let engine = self.engine.version();
        for link in links {
            let address = link.latest(&engine);
            self.ask_store(link, &address, Wanted::LastVersion, MAX_MOVES);
        }
    }

    /// The version that runs stays until Brume is opened again: the engine loses an extension whose files change.
    fn prepare_update(&mut self, link: Link, file: Vec<u8>) {
        let Some(older) = self.extensions.known.details(link.id()).cloned() else {
            return;
        };
        let Some(running) = self.extension(link.id()).map(|one| one.version.clone()) else {
            return;
        };
        let id = link.id().to_owned();
        let folder = self.paths.extensions.join(&id);
        let language = self.extension_language();
        let remote = self.queue.remote();
        thread::spawn(move || {
            let checked = check(|| package::from_store(file, &link), language);
            let Ok((package, newer)) = checked else {
                return;
            };
            // The store can give something else than what it said.
            if !is_newer(&newer.version, &running) {
                return;
            }
            let needs_answer = newer.rights.exceed(&older.rights);
            if needs_answer || write(&folder, &package, &newer).is_ok() {
                remote.run(move |app| app.keep_update(&id, newer.version, needs_answer));
            }
        });
    }

    pub(super) fn keep_update(&mut self, id: &str, version: String, needs_answer: bool) {
        self.change_extension(id, |one| {
            if needs_answer {
                one.waiting = Some(version);
            } else {
                let replaced = mem::replace(&mut one.version, version);
                one.former.get_or_insert(replaced);
                one.waiting = None;
            }
        });
    }

    /// The user looks at what a newer version asks for.
    pub(super) fn show_update(&mut self, id: &str) {
        if let Some(link) = self.store_link(id) {
            self.add(|app| app.fetch_extension(link));
        }
    }

    pub(super) fn extension_language(&self) -> &'static str {
        if self.speaks_french() { "fr" } else { "en" }
    }

    /// Whether this file can take the place of the extension that is there.
    pub(super) fn updates(&self, id: &str, details: &Details) -> bool {
        let known = self.extensions.known.details(id);
        known.is_some_and(|known| {
            matches!(known.source, Origin::Store(_))
                && known.source == details.source
                && is_newer(&details.version, &known.version)
        })
    }
}
