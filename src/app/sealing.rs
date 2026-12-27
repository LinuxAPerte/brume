//! Keeps what the user types in the page until they send it. While something is typed, each request to
//! another site waits: the frames say what their fields hold at this moment, and the request is refused
//! if it carries it.

use std::{
    collections::{BTreeSet, HashMap},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use url::Url;

use super::{
    App,
    tab::{Tab, TabId},
};
use crate::{
    engine::outgoing::OutgoingRequest,
    privacy::{
        blocker::TypedFrame,
        sealed::{self, Kind, Message, Source, Typed},
        site::{site_of, site_of_host},
    },
};

pub(super) const LOOK_TIMER: usize = 10;
pub(super) const LOOK_INTERVAL: u32 = 100;
/// Longest wait for the frames. What they had already said may be older than the text: without an answer, nothing leaves.
const PATIENCE: Duration = Duration::from_secs(10);
/// A page can still speak just after it was left.
const FAREWELL: Duration = Duration::from_secs(10);

/// A page that was left says nothing more after this silence.
const SILENCE: Duration = Duration::from_millis(300);

/// Time left to a page to say its last word when the window closes.
const LAST_WORD: Duration = Duration::from_secs(3);
/// Place of what the vault filled, which no frame announces.
const VAULT: i64 = -1;
/// A page can invent as many sites as it wants.
const MAX_STOPPED: usize = 20;

/// A site that was refused a text, for the user.
#[derive(Clone, PartialEq, serde::Serialize)]
pub struct Stopped {
    pub host: String,
    pub kind: Kind,
    pub count: u32,
}

/// A request that waits.
struct Held {
    host: String,
    site: String,
    request: OutgoingRequest,
}

#[derive(Default, PartialEq)]
enum Step {
    #[default]
    Idle,
    /// The frames are asked what they hold.
    Asking(Instant),
    /// Another thread reads the requests: a page can make them long to read.
    Searching,
}

/// What is typed in the pages of one tab.
#[derive(Default)]
pub struct Sealing {
    frames: HashMap<i64, Source>,
    former: Vec<Source>,
    left: Option<Instant>,
    /// When the empty page came, or the last request after it.
    replaced: Option<Instant>,
    /// Last time that the user sent something, with its frame.
    sent: Option<(i64, i64)>,
    step: Step,
    /// Number of the last question to the frames.
    look: u32,
    /// The question was asked after these requests.
    asked: Vec<Held>,
    /// These ones came later, and need another question.
    waiting: Vec<Held>,
    /// The engine shows the requests of the view.
    is_on: bool,
    /// What the user lets this tab say, and to which sites.
    allowed: BTreeSet<(String, Kind)>,
    /// In the order of their first request: the one on screen does not change under the pointer.
    pub stopped: Vec<Stopped>,
    /// The user went into a field, at least once.
    is_used: bool,
}

impl Sealing {
    /// The view is closed. The next one holds nothing yet.
    pub fn restart(&mut self) {
        let held = self.follow_view().waiting;
        held.into_iter().for_each(|held| held.request.refuse());
    }

    /// Goes with the view to another tab, where the answers that are awaited would not find it.
    pub fn follow_view(&mut self) -> Self {
        let next = Self {
            look: self.look,
            ..Self::default()
        };
        let mut moved = std::mem::replace(self, next);
        let asked = std::mem::take(&mut moved.asked);
        if moved.step == Step::Searching {
            // Another thread has what they carry.
            asked.into_iter().for_each(|held| held.request.refuse());
        } else {
            moved.waiting.splice(0..0, asked);
        }
        moved.step = Step::Idle;
        moved
    }

    /// The page of a closed tab is replaced by an empty one.
    pub fn replaced(&mut self) {
        self.replaced = Some(Instant::now());
    }

    /// The page of a closed tab is gone, and each of its requests has its answer. Closing the view before
    /// lets go the ones that wait, whatever they carry.
    pub fn has_finished(&self) -> bool {
        self.step == Step::Idle
            && self.waiting.is_empty()
            && self.replaced.is_some_and(|last| last.elapsed() >= SILENCE)
    }

    /// The page of a closed tab still has something to say after all this time.
    pub fn is_endless(&self) -> bool {
        self.left.is_some_and(|left| left.elapsed() >= LAST_WORD)
    }

    /// Another page takes the place of this one.
    pub fn leave(&mut self) {
        if !self.frames.is_empty() {
            self.former = std::mem::take(&mut self.frames).into_values().collect();
            self.left = Some(Instant::now());
        }
        self.stopped.clear();
    }

    /// The page of a closed tab could still send what was typed in it.
    pub fn can_speak(&self) -> bool {
        self.step != Step::Idle || self.is_used && !self.is_over()
    }

    /// Lets a site receive this kind of text from now on. The notice named no other one.
    pub fn allow(&mut self, host: &str, kind: Kind) {
        let site = site_of_host(host);
        self.stopped
            .retain(|stopped| site_of_host(&stopped.host) != site);
        self.allowed.insert((site, kind));
    }

    /// What a request to this site must not take, of all that it carries.
    fn refused(&self, site: &str, carried: &BTreeSet<Kind>) -> Option<Kind> {
        let may_leave = |kind: Kind| self.allowed.contains(&(site.to_owned(), kind));
        carried.iter().copied().rfind(|&kind| !may_leave(kind))
    }

    fn learn(&mut self, frame: TypedFrame) {
        self.is_used |= frame.used;
        let mut typed = frame.typed;
        // The button can be in another frame than the field, which does not know it.
        if let Some((sender, at)) = self.sent
            && sender != frame.frame
        {
            typed.retain(|typed| typed.at > at);
        }
        let site = site_of_host(&frame.site);
        self.frames.insert(frame.frame, Source { site, typed });
    }

    fn send(&mut self, frame: i64, at: i64) {
        self.sent = Some((frame, at));
        for (_, known) in self.frames.iter_mut().filter(|(id, _)| **id != frame) {
            known.typed.retain(|typed| typed.at > at);
        }
    }

    fn has_left(&self) -> bool {
        self.left.is_none_or(|left| left.elapsed() > FAREWELL)
    }

    /// Nothing is typed any more, and the last page had the time to say goodbye.
    fn is_over(&self) -> bool {
        self.frames.is_empty() && self.has_left()
    }

    /// What the requests are compared with.
    fn sources(&mut self) -> Vec<Source> {
        if self.has_left() {
            self.former.clear();
        }
        let sources = self.frames.values().chain(&self.former);
        sources
            .filter(|source| !source.typed.is_empty())
            .cloned()
            .collect()
    }

    /// The frames did not answer: nobody knows what these requests carry.
    fn refuse_unknown(&mut self) {
        let held = std::mem::take(&mut self.asked);
        held.into_iter().for_each(|held| held.request.refuse());
        self.step = Step::Idle;
    }

    fn refuse(&mut self, held: Held, kind: Kind) {
        held.request.refuse();
        let known = self
            .stopped
            .iter_mut()
            .find(|known| known.host == held.host);
        if let Some(known) = known {
            known.count += 1;
            // The notice must not name an address while a password wants to leave too.
            known.kind = known.kind.max(kind);
        } else if self.stopped.len() < MAX_STOPPED {
            self.stopped.push(Stopped {
                host: held.host,
                kind,
                count: 1,
            });
        }
    }
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as i64)
}

impl Tab {
    /// The requests of this tab wait from now on.
    fn seal(&mut self, frame: TypedFrame) {
        self.sealing.learn(frame);
        if !self.sealing.is_on
            && let Some(view) = &self.view
        {
            self.sealing.is_on = view.hold_requests(true).is_ok();
        }
    }
}

impl App {
    fn tab_of_extension(&mut self, extension_id: i64) -> Option<&mut Tab> {
        self.tabs
            .iter_mut()
            .chain(&mut self.downloads.parked)
            .find(|tab| tab.extension_id == Some(extension_id))
    }

    /// A page can still speak while its tab is being closed.
    fn sealed_tab(&mut self, id: TabId) -> Option<&mut Tab> {
        self.tabs
            .iter_mut()
            .chain(&mut self.downloads.parked)
            .find(|tab| tab.id == id)
    }

    pub(super) fn frame_typed(&mut self, tab: i64, frame: TypedFrame) {
        if !self.tab_of(tab).is_some_and(|tab| self.holds_typed(tab)) {
            return;
        }
        if let Some(tab) = self.tab_of_extension(tab) {
            tab.seal(frame);
        }
    }

    pub(super) fn frame_sent(&mut self, tab: i64, frame: i64, at: i64) {
        if let Some(tab) = self.tab_of_extension(tab) {
            tab.sealing.send(frame, at);
        }
    }

    /// The vault is about to fill the form of the active page.
    pub(super) fn seal_login(&mut self, origin: &str, username: &str, password: &str) {
        let host = Url::parse(origin)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned));
        let typed = |kind, text: &str| Typed {
            kind,
            text: text.to_owned(),
            at: now(),
        };
        let mut logins = vec![typed(Kind::Password, password)];
        if username.contains('@') {
            logins.push(typed(Kind::Email, username));
        }
        let frame = TypedFrame {
            frame: VAULT,
            site: host.unwrap_or_default(),
            typed: logins,
            used: true,
        };
        // The extension may not know this tab yet: only the browser speaks here.
        let id = self.tabs.active_id();
        if self.tabs.active().is_some_and(|tab| self.holds_typed(tab))
            && let Some(tab) = id.and_then(|id| self.tabs.get_mut(id))
        {
            tab.seal(frame);
        }
    }

    /// Lets a request of a page leave, or holds it until the frames say what is typed.
    pub(super) fn check_outgoing(&mut self, id: TabId, request: OutgoingRequest) {
        if let Some(tab) = self.sealed_tab(id)
            && tab.sealing.replaced.is_some()
        {
            tab.sealing.replaced();
        }
        let is_protected = {
            let mut tabs = self.tabs.iter().chain(&self.downloads.parked);
            tabs.any(|tab| tab.id == id && self.holds_typed(tab))
        };
        let Some(tab) = self.sealed_tab(id) else {
            return;
        };
        if !is_protected || tab.sealing.is_over() {
            if let Some(view) = &tab.view {
                tab.sealing.is_on = view.hold_requests(false).is_err();
            }
            return;
        }
        let Ok(url) = Url::parse(&request.url) else {
            return;
        };
        let (Some(site), Some(host)) = (site_of(&url), url.host_str()) else {
            return;
        };
        let page = Url::parse(&tab.url).ok().and_then(|url| site_of(&url));
        // The user sees where the page itself goes.
        let is_page = tab
            .target
            .as_ref()
            .is_some_and(|target| target.url == request.url);
        if page.as_ref() == Some(&site) || is_page {
            return;
        }
        tab.sealing.waiting.push(Held {
            host: host.to_owned(),
            site,
            request,
        });
        self.ask_frames(id);
    }

    /// One question for every request that waits.
    pub(super) fn ask_frames(&mut self, id: TabId) {
        let Some(tab) = self.sealed_tab(id) else {
            return;
        };
        let sealing = &mut tab.sealing;
        if sealing.step != Step::Idle || sealing.waiting.is_empty() {
            return;
        }
        sealing.asked = std::mem::take(&mut sealing.waiting);
        sealing.look += 1;
        let frames = sealing.frames.keys().copied();
        let frames: Vec<_> = frames.filter(|&frame| frame != VAULT).collect();
        let Some(extension_id) = tab.extension_id.filter(|_| !frames.is_empty()) else {
            return self.search(id);
        };
        sealing.step = Step::Asking(Instant::now());
        let look = sealing.look;
        self.blocker.read_fields(look, extension_id, &frames);
        self.window.set_timer(LOOK_TIMER, LOOK_INTERVAL);
    }

    pub(super) fn fields_read(&mut self, look: u32, tab: i64, frames: Vec<TypedFrame>) {
        let Some(tab) = self.tab_of_extension(tab) else {
            return;
        };
        for frame in frames {
            // The page can have changed since the question.
            if tab.sealing.frames.contains_key(&frame.frame) {
                tab.sealing.learn(frame);
            }
        }
        if tab.sealing.look == look && matches!(tab.sealing.step, Step::Asking(_)) {
            let id = tab.id;
            self.search(id);
        }
    }

    /// A frame that never answers does not keep the requests waiting for ever, nor a page that was closed its view.
    pub(super) fn end_looks(&mut self) {
        let mut is_asking = false;
        let mut late = Vec::new();
        for tab in self.tabs.iter().chain(&self.downloads.parked) {
            if let Step::Asking(since) = tab.sealing.step {
                is_asking = true;
                if since.elapsed() >= PATIENCE {
                    late.push(tab.id);
                }
            }
        }
        for id in late {
            if let Some(tab) = self.sealed_tab(id) {
                tab.sealing.refuse_unknown();
            }
            self.ask_frames(id);
        }
        self.release_parked_tabs();
        let mut parked = self.downloads.parked.iter();
        if !is_asking && !parked.any(|tab| tab.sealing.can_speak()) {
            self.window.stop_timer(LOOK_TIMER);
        }
    }

    fn search(&mut self, id: TabId) {
        let remote = self.queue.remote();
        let Some(tab) = self.sealed_tab(id) else {
            return;
        };
        let sealing = &mut tab.sealing;
        sealing.step = Step::Searching;
        let look = sealing.look;
        let sources = sealing.sources();
        if sources.is_empty() {
            return self.end_search(id, look, &[]);
        }
        let messages = sealing.asked.iter_mut().map(|held| Message {
            site: held.site.clone(),
            address: held.request.url.clone(),
            body: std::mem::take(&mut held.request.body),
        });
        let messages: Vec<_> = messages.collect();
        thread::spawn(move || {
            let found = sealed::search(&sources, &messages);
            remote.run(move |app| app.end_search(id, look, &found));
        });
    }

    /// `found` follows the order of the requests.
    fn end_search(&mut self, id: TabId, look: u32, found: &[BTreeSet<Kind>]) {
        let Some(tab) = self.sealed_tab(id) else {
            return;
        };
        let sealing = &mut tab.sealing;
        if sealing.look != look || sealing.step != Step::Searching {
            return;
        }
        sealing.step = Step::Idle;
        // The others leave when they are dropped.
        for (held, carried) in std::mem::take(&mut sealing.asked).into_iter().zip(found) {
            if let Some(kind) = sealing.refused(&held.site, carried) {
                sealing.refuse(held, kind);
            }
        }
        self.ask_frames(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_only_for_what_the_notice_named() {
        let mut sealing = Sealing::default();
        let both = BTreeSet::from([Kind::Email, Kind::Password]);
        assert_eq!(sealing.refused("example.org", &both), Some(Kind::Password));
        sealing.allow("www.example.org", Kind::Email);
        let email = BTreeSet::from([Kind::Email]);
        assert_eq!(sealing.refused("example.org", &email), None);
        assert_eq!(sealing.refused("example.org", &both), Some(Kind::Password));
        assert_eq!(sealing.refused("example.net", &email), Some(Kind::Email));
        sealing.allow("www.example.org", Kind::Password);
        assert_eq!(sealing.refused("example.org", &both), None);
        assert_eq!(sealing.refused("example.org", &BTreeSet::new()), None);
    }

    #[test]
    fn a_page_has_finished_when_it_is_gone_and_silent() {
        let ago = |time| Instant::now().checked_sub(time);
        let mut sealing = Sealing {
            left: Some(Instant::now()),
            ..Sealing::default()
        };
        assert!(!sealing.has_finished(), "the page is still there");
        sealing.replaced();
        assert!(!sealing.has_finished(), "it can still be heard");
        sealing.replaced = ago(SILENCE);
        assert!(sealing.has_finished() && !sealing.is_endless());
        sealing.step = Step::Searching;
        assert!(!sealing.has_finished(), "a request waits for its answer");
        sealing.left = ago(LAST_WORD);
        assert!(sealing.is_endless());
    }
}
