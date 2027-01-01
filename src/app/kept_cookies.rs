//! The cookies of the sites where the user stays signed in, on Linux. The engine writes nothing on the disk: Brume
//! writes these ones itself, encrypted, each time they change, and gives them back before the first page.

use std::{
    cell::Cell,
    collections::BTreeSet,
    mem,
    path::PathBuf,
    rc::Rc,
    sync::mpsc::{self, Sender},
    thread::{self, JoinHandle},
};

use super::{App, session::erase, veil::Reason};
use crate::{
    engine::{KeptCookie, environment::Environment},
    platform::{Result, seal},
    privacy::site::site_of_host,
    storage::sealed,
};

const PURPOSE: &str = "cookies";
pub(super) const COOKIES_TIMER: usize = 40;
/// The changes of this time are written together.
const DELAY: u32 = 500;

#[derive(Default)]
pub struct KeptCookies {
    /// The key has a safe place. Without one, no site can be kept.
    pub is_safe: bool,
    /// What the file holds.
    written: Vec<KeptCookie>,
    /// Those that were kept at the last look.
    sites: BTreeSet<String>,
    /// The next change matters. The engine tells the changes of every site, many times in a row.
    listens: Rc<Cell<bool>>,
    /// Counts the looks at the engine: an answer that comes after a newer look is too old.
    looks: u32,
    /// The engine that starts has them.
    are_back: bool,
    writer: Option<Writer>,
}

/// Writes the file away from the window, which a slow disk would stop.
struct Writer {
    lists: Sender<Vec<KeptCookie>>,
    thread: JoinHandle<()>,
}

impl Writer {
    fn new(path: PathBuf) -> Self {
        let (lists, received) = mpsc::channel::<Vec<KeptCookie>>();
        let thread = thread::spawn(move || {
            while let Ok(list) = received.recv() {
                let newest = received.try_iter().last().unwrap_or(list);
                // The former file can hold a site that is not kept any more: better none than this one.
                if newest.is_empty() || sealed::write(&path, PURPOSE, &newest).is_err() {
                    let _ = erase(&path);
                }
            }
        });
        Self { lists, thread }
    }
}

fn of_sites(cookies: Vec<KeptCookie>, sites: &BTreeSet<String>) -> Vec<KeptCookie> {
    let is_kept =
        |cookie: &KeptCookie| sites.contains(&site_of_host(cookie.domain.trim_start_matches('.')));
    let mut kept: Vec<_> = cookies.into_iter().filter(is_kept).collect();
    kept.sort();
    kept
}

/// Reads the file. Without the key, it stays for another time.
pub(super) fn read(path: &std::path::Path) -> Vec<KeptCookie> {
    sealed::read(path, PURPOSE).unwrap_or_default()
}

impl App {
    /// The cookies of the last time, for the first engine.
    pub(super) fn cookies_are_read(&mut self, cookies: Vec<KeptCookie>) {
        self.cookies.written = cookies;
        self.leave_out_other_sites();
    }

    /// The list can have changed without this file: Brume stopped between the two, or the user wrote in the settings.
    fn leave_out_other_sites(&mut self) {
        if self.sites_with_cookies().is_empty() {
            // Even without the key.
            self.cookies.written.clear();
            let _ = erase(&self.paths.cookies);
        } else if self.cookies.is_safe {
            self.keep_cookies(self.cookies.written.clone());
        }
    }

    /// Waits for the keyring: must be called on another thread.
    pub(super) fn look_for_safe_place(remote: &super::queue::Remote) {
        let is_safe = seal::has_safe_place();
        remote.run(move |app| {
            app.cookies.is_safe = is_safe;
            app.leave_out_other_sites();
            app.cookies_changed();
        });
    }

    /// Nothing of a site that is behind the veil is kept.
    fn sites_with_cookies(&self) -> BTreeSet<String> {
        &self.settings.kept_sites - &self.settings.veiled_sites
    }

    /// Gives a new engine the cookies that it must have before its first page. Without an answer, `engine_started` is
    /// called again once they are there.
    pub(super) fn bring_cookies_back(
        &mut self,
        environment: Result<Environment>,
    ) -> Option<Result<Environment>> {
        let Ok(environment) = environment else {
            return Some(environment);
        };
        let cookies = of_sites(self.cookies.written.clone(), &self.sites_with_cookies());
        if cookies.is_empty() || mem::take(&mut self.cookies.are_back) {
            let (listens, queue) = (self.cookies.listens.clone(), self.queue.clone());
            environment.when_cookies_change(move || {
                if listens.replace(false) {
                    queue.then(App::cookies_changed);
                }
            });
            self.queue.then(App::cookies_changed);
            return Some(Ok(environment));
        }
        self.cookies.are_back = true;
        let (queue, filled) = (self.queue.clone(), environment.clone());
        environment.put_back(&cookies, move || {
            queue.then(move |app| app.engine_started(Ok(filled)));
        });
        None
    }

    fn keeps_cookies(&self) -> bool {
        self.cookies.is_safe && !self.sites_with_cookies().is_empty()
    }

    pub(super) fn cookies_changed(&mut self) {
        if self.keeps_cookies() {
            self.window.set_timer(COOKIES_TIMER, DELAY);
        }
    }

    pub(super) fn look_at_cookies(&mut self) {
        self.window.stop_timer(COOKIES_TIMER);
        let environment = self.engine.environment();
        let Some(environment) = environment.filter(|_| self.keeps_cookies()) else {
            return;
        };
        // What changes from now on is for the next look.
        self.cookies.listens.set(true);
        self.cookies.looks += 1;
        let (queue, look) = (self.queue.clone(), self.cookies.looks);
        environment.every_cookie(move |cookies| {
            queue.then(move |app| {
                if app.cookies.looks == look {
                    app.keep_cookies(cookies);
                }
            })
        });
    }

    /// `cookies` are those of every site.
    fn keep_cookies(&mut self, cookies: Vec<KeptCookie>) {
        if self.veil_reason() == Some(Reason::Window) {
            return;
        }
        let kept = of_sites(cookies, &self.sites_with_cookies());
        if kept != self.cookies.written {
            let path = &self.paths.cookies;
            let writer = self
                .cookies
                .writer
                .get_or_insert_with(|| Writer::new(path.clone()));
            // The thread only ends with the browser.
            let _ = writer.lists.send(kept.clone());
            self.cookies.written = kept;
        }
    }

    /// Called after each change: nearly always, the sites are the same.
    pub(super) fn follow_kept_sites(&mut self) {
        let sites = self.sites_with_cookies();
        if sites == self.cookies.sites {
            return;
        }
        let former = mem::replace(&mut self.cookies.sites, sites);
        if !former.is_subset(&self.cookies.sites) {
            if self.cookies.is_safe {
                self.keep_cookies(self.cookies.written.clone());
            } else {
                // Without the key, the site cannot be taken out of the file alone.
                self.cookies.written.clear();
                let _ = erase(&self.paths.cookies);
            }
        }
        self.cookies_changed();
    }

    /// The engine is about to stop, with what changed a moment ago.
    pub(super) fn keep_last_cookies(&mut self) {
        self.cookies.looks += 1;
        let environment = self.engine.environment();
        let environment = environment.filter(|_| self.keeps_cookies());
        if let Some(cookies) = environment.and_then(Environment::every_cookie_now) {
            self.keep_cookies(cookies);
        }
    }

    /// Waits until the file is as it must stay.
    pub(super) fn end_cookies(&mut self) {
        self.keep_last_cookies();
        if let Some(Writer { lists, thread }) = self.cookies.writer.take() {
            drop(lists);
            let _ = thread.join();
        }
    }
}
