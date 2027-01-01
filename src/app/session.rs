//! The addresses of the open tabs, written as they change: when Brume did not close by itself, the next start offers to
//! open them again. Closing Brume erases them, unless the user asked to find the tabs again at each start.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc::{self, Sender},
    thread::{self, JoinHandle},
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    App,
    opening::Pending,
    sleep::Step,
    tab::{Kind, Tab, TabId},
    veil::Reason,
};
use crate::storage::sealed;

const PURPOSE: &str = "session";
pub(super) const SESSION_TIMER: usize = 17;
/// The changes of this time are written together.
const DELAY: u32 = 2000;

/// What a card proposes above the page. One at a time, the first one first.
#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Offer {
    /// The tabs that a sudden stop took away.
    Reopen,
    /// A site where the user just signed in.
    Stay,
    /// The engine was corrected: it must start again to use it.
    Engine,
    /// Brume as the browser of the computer, once.
    Default,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Open {
    pub addresses: Vec<String>,
    /// The one that was in front.
    active: usize,
    /// Brume wrote it when it closed: no sudden stop came after.
    pub is_whole: bool,
}

/// Writes the file away from the window, which a slow disk would stop.
struct Writer {
    lists: Sender<Open>,
    thread: JoinHandle<()>,
}

impl Writer {
    fn new(path: PathBuf) -> Self {
        let (lists, received) = mpsc::channel::<Open>();
        let thread = thread::spawn(move || {
            while let Ok(list) = received.recv() {
                let newest = received.try_iter().last().unwrap_or(list);
                // Nothing that the user does depends on this file: the next change tries again.
                let _ = store(&path, &newest);
            }
        });
        Self { lists, thread }
    }
}

fn store(path: &Path, open: &Open) -> io::Result<()> {
    if open.addresses.is_empty() {
        return erase(path);
    }
    sealed::write(path, PURPOSE, open)
}

/// With the copy that a stop in the middle of a writing leaves.
pub fn erase(path: &Path) -> io::Result<()> {
    for file in [path.with_extension("new"), path.to_owned()] {
        match fs::remove_file(file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

/// A file that cannot be read has nothing to offer.
pub fn read(path: &Path) -> Open {
    let of_before_0_5 = || {
        let addresses = sealed::read(path, PURPOSE).unwrap_or_default();
        Open {
            addresses,
            ..Open::default()
        }
    };
    sealed::read(path, PURPOSE).unwrap_or_else(|_| of_before_0_5())
}

pub struct Session {
    /// Those of the start before, until the user answers. They stay in the file.
    former: Vec<String>,
    written: Vec<String>,
    is_waiting: bool,
    writer: Writer,
}

impl Session {
    pub fn new(path: PathBuf, former: Vec<String>) -> Self {
        Self {
            written: former.clone(),
            former,
            is_waiting: false,
            writer: Writer::new(path),
        }
    }

    fn write(&mut self, list: Vec<String>) {
        if list != self.written {
            // The thread only ends with the session.
            let addresses = list.clone();
            let _ = self.writer.lists.send(Open {
                addresses,
                ..Open::default()
            });
            self.written = list;
        }
    }

    /// Waits until the file is as it must stay.
    fn end(self, last: Option<Open>) {
        if let Some(last) = last {
            let _ = self.writer.lists.send(last);
        }
        drop(self.writer.lists);
        let _ = self.writer.thread.join();
    }
}

impl App {
    /// Called after each change: nearly always, the list is the same.
    pub(super) fn follow_session(&mut self) {
        let list = self.session_list();
        if let (Some(list), Some(session)) = (list, &mut self.session)
            && !session.is_waiting
            && list != session.written
        {
            session.is_waiting = true;
            self.window.set_timer(SESSION_TIMER, DELAY);
        }
    }

    pub(super) fn write_session(&mut self) {
        self.window.stop_timer(SESSION_TIMER);
        let list = self.session_list();
        if let Some(session) = &mut self.session {
            session.is_waiting = false;
            if let Some(list) = list {
                session.write(list);
            }
        }
    }

    /// `None` when what is written must stay as it is: under the veil of the window, no page leaves a trace.
    fn session_list(&self) -> Option<Vec<String>> {
        let session = self.session.as_ref()?;
        let is_wanted = self.settings.offer_reopen || self.settings.reopen_tabs;
        if !is_wanted || self.veil_reason() == Some(Reason::Window) {
            return None;
        }
        let is_kept = |tab: &&Tab| {
            tab.kind == Kind::Page
                && tab.shown_url().starts_with("http")
                && tab.bubble.is_none()
                && !self.veils(tab)
        };
        let mut list = session.former.clone();
        for tab in self.tabs.iter().filter(is_kept) {
            let url = tab.shown_url();
            if !session.former.iter().any(|former| former == url) {
                list.push(url.to_owned());
            }
        }
        Some(list)
    }

    pub(super) fn end_session(&mut self) {
        // Without an engine that works, the user did not choose to leave.
        let erases = self.failure.is_none();
        let last = if self.settings.reopen_tabs {
            self.tabs_for_the_next_start()
        } else {
            erases.then(Open::default)
        };
        match self.session.take() {
            Some(session) => session.end(last),
            None if erases && !self.settings.reopen_tabs && !self.options.is_demo => {
                let _ = erase(&self.paths.session);
            }
            None => {}
        }
    }

    /// The groups have their own file when the user keeps them, and come back from there.
    fn tabs_for_the_next_start(&self) -> Option<Open> {
        let mut addresses = self.session_list()?;
        let grouped = |tab: &Tab| self.settings.keep_groups && tab.group.is_some();
        let loose = |url: &String| {
            self.tabs
                .iter()
                .any(|tab| !grouped(tab) && tab.shown_url() == url)
        };
        addresses.retain(loose);
        let front = self.tabs.active().map(Tab::shown_url);
        let active = addresses.iter().position(|url| Some(url.as_str()) == front);
        Some(Open {
            addresses,
            active: active.unwrap_or_default(),
            is_whole: true,
        })
    }

    /// Without a question, as the user asked. A link that another program opened stays in front.
    pub(super) fn find_the_tabs_again(&mut self, open: Open) {
        let is_empty = |tab: &Tab| tab.kind == Kind::NewTab;
        let may_show = self.tabs.active().is_some_and(is_empty);
        let tabs = self.add_asleep(open.addresses);
        let mut groups = Vec::new();
        while let Some(first) = self.bring_group_back(0) {
            groups.push(first);
        }
        let front = tabs.get(open.active).or(groups.first());
        if let Some(&front) = front.filter(|_| may_show) {
            self.show_instead_of_the_empty_tab(front);
        }
        // Until this is written, a sudden stop would open the same pages again.
        self.write_session();
    }

    pub(super) fn forget_unwanted_session(&mut self) {
        let is_wanted = self.settings.offer_reopen || self.settings.reopen_tabs;
        if let Some(session) = self.session.as_mut().filter(|_| !is_wanted) {
            session.former.clear();
            session.write(Vec::new());
        }
    }

    fn offer(&self) -> Option<Offer> {
        let former = self.session.as_ref().map(|session| &session.former);
        if former.is_some_and(|former| !former.is_empty()) {
            Some(Offer::Reopen)
        } else if self.staying.site.is_some() {
            Some(Offer::Stay)
        } else {
            self.updates
                .engine_waits
                .then_some(Offer::Engine)
                .or_else(|| self.default_browser.is_offered.then_some(Offer::Default))
        }
    }

    /// Like the card of a new version, never above a film.
    pub(super) fn offer_state(&self) -> Value {
        match self.offer().filter(|_| !self.is_fullscreen()) {
            Some(Offer::Reopen) => {
                let count = self.session.as_ref().map(|session| session.former.len());
                json!({ "kind": "reopen", "count": count })
            }
            Some(Offer::Stay) => json!({ "kind": "stay", "site": self.staying.site }),
            Some(Offer::Engine) => {
                json!({ "kind": "engine", "isBusy": self.downloads.running() > 0 })
            }
            Some(Offer::Default) => json!({ "kind": "default" }),
            None => Value::Null,
        }
    }

    pub(super) fn answer_offer(&mut self, offer: Offer, accepts: bool) {
        if self.offer() != Some(offer) {
            return;
        }
        match offer {
            Offer::Reopen => {
                let former = self
                    .session
                    .as_mut()
                    .map(|session| std::mem::take(&mut session.former));
                if accepts {
                    self.bring_back(former.unwrap_or_default());
                }
                // Under the veil of the window nothing is written: the list of before stays for the tabs that came back.
                let list = self.session_list().or((!accepts).then(Vec::new));
                if let (Some(session), Some(list)) = (&mut self.session, list) {
                    session.write(list);
                }
            }
            Offer::Stay => self.answer_staying(accepts),
            Offer::Engine if !accepts => self.updates.engine_waits = false,
            Offer::Engine if self.downloads.running() == 0 => self.renew_engine(),
            Offer::Engine => {}
            Offer::Default => {
                self.default_browser.is_offered = false;
                if accepts {
                    self.choose_browser();
                }
            }
        }
    }

    fn bring_back(&mut self, addresses: Vec<String>) {
        let tabs = self.add_asleep(addresses);
        if let Some(&first) = tabs.first() {
            self.show_instead_of_the_empty_tab(first);
        }
    }

    /// Each page opens when the user goes to it.
    fn add_asleep(&mut self, addresses: Vec<String>) -> Vec<TabId> {
        let mut added = Vec::new();
        for url in addresses {
            let tab = self.tabs.add(Kind::Page, None);
            tab.url = url;
            tab.pending = Some(Pending::Open);
            tab.sleep.step = Step::Closed;
            added.push(tab.id);
        }
        added
    }

    fn show_instead_of_the_empty_tab(&mut self, id: TabId) {
        let empty = self.tabs.active().filter(|tab| tab.kind == Kind::NewTab);
        let empty = empty.map(|tab| tab.id);
        self.select_tab(id);
        if let Some(empty) = empty {
            self.close_tab(empty);
        }
    }

    /// The new engine takes the place of the one that runs. What is hidden from the others does not come back.
    fn renew_engine(&mut self) {
        let hidden = self
            .tabs
            .iter()
            .filter(|tab| tab.bubble.is_some() || self.veils(tab));
        let hidden: Vec<_> = hidden.map(|tab| tab.id).collect();
        for id in hidden {
            self.close_tab(id);
        }
        self.restart_engine();
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("brume-session-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_last_list_is_the_one_that_stays_and_no_address_can_be_read_in_the_file() {
        let folder = folder("last");
        let path = folder.join("session.bin");
        let mut session = Session::new(path.clone(), Vec::new());
        for number in 0..50 {
            session.write(vec![format!("https://example.com/{number}")]);
        }
        session.end(None);
        assert_eq!(read(&path).addresses, ["https://example.com/49"]);
        let bytes = fs::read(&path).unwrap();
        assert!(!bytes.windows(7).any(|part| part == b"example"));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_end_erases_the_list_and_what_a_stop_left_of_it() {
        let folder = folder("end");
        let path = folder.join("session.bin");
        let open = |address: &str| Open {
            addresses: vec![address.into()],
            ..Open::default()
        };
        store(&path, &open("https://example.com/")).unwrap();
        fs::write(path.with_extension("new"), "half").unwrap();
        Session::new(path.clone(), read(&path).addresses).end(Some(Open::default()));
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
        fs::write(&path, "damaged").unwrap();
        assert!(read(&path).addresses.is_empty());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_list_of_a_former_version_is_still_read() {
        let folder = folder("former");
        let path = folder.join("session.bin");
        sealed::write(&path, PURPOSE, &["https://example.com/"]).unwrap();
        let open = read(&path);
        assert_eq!(open.addresses, ["https://example.com/"]);
        // It was only written by a sudden stop.
        assert!(!open.is_whole);
        fs::remove_dir_all(folder).unwrap();
    }
}
