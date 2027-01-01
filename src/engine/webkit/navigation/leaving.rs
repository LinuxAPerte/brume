//! The page that the user leaves can go elsewhere by itself at the same time. The engine then gives up the page of the user,
//! and only says so when it had started. Here, the page of the user is opened again.

use std::{rc::Rc, time::Duration};

use gtk::glib;
use webkit::prelude::*;

use super::{Cover, Journey};
use crate::engine::LoadError;

/// The time that the engine has to start the program of the next page, when it needs a new one.
const LAUNCH: Duration = Duration::from_secs(1);

/// The time that the engine has to say what comes in the place of a page that it gives up.
const SILENCE: Duration = Duration::from_millis(200);

impl Journey {
    pub fn open(&self, address: &str) {
        self.expect(address);
        self.load(address);
    }

    pub(super) fn load(&self, address: &str) {
        self.asked.replace(Some(address.to_owned()));
        self.loads.set(self.loads.get() + 1);
        self.page.web.load_uri(address);
    }

    pub(super) fn expect(&self, address: &str) {
        // The same address asked twice makes the engine ask twice.
        let loads = self.loads.get();
        let is_coming = self.is_coming(address);
        self.give_up();
        self.loads.set(if is_coming { loads } else { 0 });
        self.is_retried.set(false);
        self.asked.replace(Some(address.to_owned()));
        // A click before that has nothing to do with this page.
        if let Some(known) = &mut *self.doubtful.borrow_mut() {
            known.is_click = false;
        }
    }

    /// Where the last navigation goes.
    pub(super) fn target(&self) -> String {
        let current = self.current.borrow();
        current
            .as_ref()
            .map(|current| current.url.clone())
            .unwrap_or_default()
    }

    /// The user already goes there.
    fn is_coming(&self, address: &str) -> bool {
        self.asked.borrow().as_deref() == Some(address)
            || self.is_awaited.get() && self.is_current(address)
    }

    /// The page being left, or one of its frames, wants the very page that the user opens. Otherwise, one that guesses the
    /// address could start it and stop it without end, and pass for it.
    pub(super) fn is_echo(&self, address: &str) -> bool {
        let loads = self.loads.get();
        self.loads.set(loads.saturating_sub(1));
        loads == 0 && self.is_coming(address)
    }

    /// The user no longer wants the page that was coming.
    pub fn give_up(&self) {
        self.asked.take();
        self.loads.set(0);
        self.is_unheard.set(false);
        self.is_awaited.set(false);
        self.is_lost.set(false);
        self.unstarted.set(0);
        self.cover.set(Cover::None);
        self.allow_scripts(true);
    }

    /// The user can choose to stay. The engine then says nothing, and still gives the other address when the page goes
    /// elsewhere, maybe much later.
    pub fn is_questioned(&self) {
        self.is_awaited.set(false);
        self.unstarted.set(0);
    }

    /// The engine received a document for the page, or for one of its frames.
    pub fn receives(&self, address: String) {
        let mut documents = self.page.documents.borrow_mut();
        if !documents.contains(&address) {
            documents.push(address);
        }
    }

    /// What this address gives is not a page: the one on the screen stays.
    pub fn is_no_page(&self, address: &str) {
        if self.is_current(address) {
            self.is_awaited.set(false);
        }
    }

    fn allow_scripts(&self, are_allowed: bool) {
        if let Some(settings) = WebViewExt::settings(&self.page.web) {
            settings.set_enable_javascript(are_allowed);
        }
    }

    /// The user has followed a link of the page on the screen instead.
    pub(super) fn follow_link(&self) {
        if self.is_lost.take() {
            self.is_awaited.set(false);
            self.error.set(Some(LoadError::Other));
            self.end();
        }
    }

    /// The page that loads had started under the address of the one of the user.
    pub(super) fn is_usurped(&self, address: &str) -> bool {
        let doubtful = self.doubtful.borrow();
        let is_doubtful = doubtful
            .as_ref()
            .is_some_and(|known| known.address == address);
        is_doubtful && !self.is_current(address) && self.cover.get() != Cover::Asked
    }

    /// The engine gives something up, and neither the user nor the browser asked it to. Even when it is another address: it
    /// does not name a page of the user that has not started.
    pub(super) fn is_held_back(&self, address: &str, error: &glib::Error) -> bool {
        let is_known = error.matches(webkit::NetworkError::Cancelled) || self.is_current(address);
        is_known && self.is_awaited.get() && self.asked.borrow().is_none()
    }

    /// A script that calls `stop()` before the start makes the engine forget the address without a word. The page answers after
    /// all that it was doing: by then, the next one has started, or only waits for its program.
    pub(super) fn watch_start(self: &Rc<Self>) {
        // An empty page holds nothing back.
        if self.is_retried.get() || self.page.shown.borrow().is_empty() {
            return;
        }
        let id = self.id();
        self.unstarted.set(id);
        let journey = Rc::downgrade(self);
        self.page.ask(move || {
            glib::timeout_add_local_once(LAUNCH, move || {
                let journey = journey.upgrade();
                if let Some(journey) = journey.filter(|journey| journey.unstarted.get() == id) {
                    journey.recover();
                }
            });
        });
    }

    /// The page that comes can have another program than the one that was asked for the page of the user, and that goes with its
    /// own page. The new one only answers after all that it was asked itself.
    pub(super) fn ask_again(self: &Rc<Self>) {
        let asked = self.asked.borrow().clone().unwrap_or_default();
        if asked.is_empty() || asked == *self.page.shown.borrow() {
            return;
        }
        self.is_unheard.set(true);
        let journey = Rc::downgrade(self);
        self.page.ask(move || {
            let journey = journey.upgrade();
            if let Some(journey) = journey.filter(|journey| journey.is_unheard.get()) {
                journey.load(&asked);
            }
        });
    }

    /// The user may have followed a link: the engine only says so after.
    pub(super) fn wait_a_little(self: &Rc<Self>) {
        self.is_lost.set(true);
        // The page of the link can need a program, which takes longer than this.
        if self
            .doubtful
            .borrow()
            .as_ref()
            .is_some_and(|it| it.is_click)
        {
            return self.follow_link();
        }
        let journey = Rc::downgrade(self);
        glib::timeout_add_local_once(SILENCE, move || {
            if let Some(journey) = journey.upgrade().filter(|journey| journey.is_lost.get()) {
                journey.recover();
            }
        });
    }

    /// An empty page takes the place of the one that did it, then the one of the user is opened again. Only once: after that,
    /// the browser says that it could not open.
    pub(super) fn recover(&self) {
        let is_retried = self.is_retried.replace(true);
        self.error.set(is_retried.then_some(LoadError::HeldBack));
        self.empty(&self.target());
    }

    /// Another page comes before the one of the user, or before the empty one: it was already on its way.
    pub(super) fn is_outrun(&self, address: &str) -> bool {
        let is_before = match self.cover.get() {
            // The engine shows this one itself for an address that is not for pages.
            Cover::None => {
                address != "about:blank" && (self.unstarted.get() != 0 || self.is_lost.get())
            }
            Cover::Asked => true,
            Cover::Loading => false,
        };
        is_before && !self.is_current(address)
    }

    /// It can have a program of its own, which knows nothing of what was asked before.
    pub(super) fn clear_away(&self) {
        match self.cover.get() {
            Cover::Asked => self.empty(&self.target()),
            _ => self.recover(),
        }
    }

    /// Leaves an empty page at an address that cannot be shown.
    pub fn cover(&self, address: &str, error: LoadError) {
        self.know(address);
        // Otherwise, another navigation has already taken its place.
        if self.is_running.get() && self.is_current(address) {
            self.error.set(Some(error));
            self.empty(address);
        }
    }

    /// Puts an empty page at this address.
    pub(super) fn empty(&self, address: &str) {
        self.is_awaited.set(false);
        self.is_lost.set(false);
        self.unstarted.set(0);
        self.cover.set(Cover::Asked);
        // The page on the screen could prevent this one too.
        self.allow_scripts(false);
        self.page.web.load_alternate_html(" ", address, None);
    }

    /// The empty page has arrived.
    pub(super) fn emptied(&self) {
        self.cover.set(Cover::Loading);
        self.allow_scripts(true);
    }

    /// The empty page is there to be replaced, not to explain an error.
    pub(super) fn is_emptied(&self) -> bool {
        self.cover.get() == Cover::Loading && self.error.get().is_none()
    }

    pub(super) fn open_again(&self, address: &str) {
        self.cover.set(Cover::None);
        self.load(address);
    }
}
