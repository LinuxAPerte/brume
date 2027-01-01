//! Follows the page of a view from one address to the next.
//!
//! The engine asks before each navigation, but never says whether it is for the page or for one of its
//! frames. The address of the view tells it when the browser chose the address, and after a redirection.
//! Otherwise the answer comes with the first request of the page: until then, the rule `https_only` of
//! `filters` stops an address without encryption.

mod leaving;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gtk::glib;
use url::Url;
use webkit::prelude::*;

use super::{
    blocker::Blocker,
    dialogs::ScriptDialog,
    errors, extensions,
    filters::Filters,
    sign_in::{self, SignInRequest},
    views::Page,
};
use crate::engine::{LoadError, Navigation, OutsideLink, ViewEvent};

/// Addresses that the engine shows itself.
const SHOWN: &[&str] = &[
    "http",
    "https",
    "about",
    "blob",
    "data",
    "file",
    "javascript",
];

/// A link of the page itself, which does not tell where it comes from. The page can be a drawing.
const FOLLOW: &str =
    "(href => Object.assign(document.createElementNS('http://www.w3.org/1999/xhtml', 'a'),
    { href, target: '_self', referrerPolicy: 'no-referrer' }).click())";

thread_local! {
    /// Never zero, which means that there is no navigation.
    static LAST_ID: Cell<u64> = const { Cell::new(0) };
}

fn next_id() -> u64 {
    LAST_ID.set(LAST_ID.get() + 1);
    LAST_ID.get()
}

/// After an error, an empty page takes the address that failed: the browser draws its own page above it.
#[derive(Clone, Copy, Default, PartialEq)]
enum Cover {
    #[default]
    None,
    /// The navigation that failed is not over yet.
    Asked,
    Loading,
}

/// The address that would receive a form a second time: the engine sends it without a word to show its answer again, after
/// the button Back as after a reload.
fn sent_again(decision: &webkit::NavigationPolicyDecision) -> Option<String> {
    let mut action = decision.navigation_action()?;
    let is_known = matches!(
        action.navigation_type(),
        webkit::NavigationType::BackForward | webkit::NavigationType::FormResubmitted
    );
    let request = action.request().filter(|_| is_known)?;
    let is_post = request.http_method().is_some_and(|method| method == "POST");
    request.uri().filter(|_| is_post).map(Into::into)
}

struct Doubtful {
    address: String,
    is_click: bool,
    sends_form: bool,
}

pub(super) struct Journey {
    page: Rc<Page>,
    filters: Rc<Filters>,
    /// The navigation that was accepted last.
    current: RefCell<Option<Navigation>>,
    is_running: Cell<bool>,
    error: Cell<Option<LoadError>>,
    cover: Cell<Cover>,
    /// The next address, when the browser itself asked for it.
    asked: RefCell<Option<String>>,
    /// The page that the browser asked for has not taken the place of the one on the screen yet.
    is_awaited: Cell<bool>,
    /// The engine gave it up although nobody asked it to.
    is_lost: Cell<bool>,
    /// It has been opened again for this reason.
    is_retried: Cell<bool>,
    /// The navigation that the engine was allowed to do, and has not started yet. Zero when there is none.
    unstarted: Cell<u64>,
    /// The pages that the browser asked for, and that the engine has not asked about yet.
    loads: Cell<u32>,
    /// The program that was asked for the page of the user may have gone without a word.
    is_unheard: Cell<bool>,
    /// A page has started to load, but the view still gives the address of the one before.
    is_unknown: Cell<bool>,
    /// The last navigation that could not be told from the one of a frame.
    doubtful: RefCell<Option<Doubtful>>,
    /// Came before the address of the page that asks.
    early_questions: RefCell<Vec<webkit::AuthenticationRequest>>,
}

impl Journey {
    pub fn new(page: Rc<Page>, filters: Rc<Filters>) -> Rc<Self> {
        Rc::new(Self {
            page,
            filters,
            current: RefCell::default(),
            is_running: Cell::default(),
            error: Cell::default(),
            cover: Cell::default(),
            asked: RefCell::default(),
            is_awaited: Cell::default(),
            is_lost: Cell::default(),
            is_retried: Cell::default(),
            unstarted: Cell::default(),
            loads: Cell::default(),
            is_unheard: Cell::default(),
            is_unknown: Cell::default(),
            doubtful: RefCell::default(),
            early_questions: RefCell::default(),
        })
    }

    /// Like the page itself would do.
    pub fn replace(&self, address: &str) {
        // The engine takes it for something that the page does.
        self.expect("");
        self.page.call("location.replace", address, "");
    }

    pub fn opens_tab(&self, decision: &webkit::NavigationPolicyDecision) -> bool {
        Blocker::open_tab(&self.page, &self.filters, decision).is_some()
    }

    /// Answers the engine, which wants to go to an address.
    pub fn decide(self: &Rc<Self>, decision: &webkit::NavigationPolicyDecision) {
        match self.cover.get() {
            Cover::None => {}
            // The page being left wants to go elsewhere: the engine never asks for the empty one.
            Cover::Asked => return decision.ignore(),
            Cover::Loading => return decision.use_(),
        }
        if self.opens_tab(decision) {
            return;
        }
        if let Some(address) = sent_again(decision) {
            // Until the answer, the page on the screen is not the one of this address, which the view already gives.
            let shown = self.page.web.main_resource().and_then(|page| page.uri());
            if let Some(shown) = shown {
                self.page.shown.replace(shown.clone().into());
                self.page.client.event(ViewEvent::UrlChanged(shown.into()));
            }
            let dialog = ScriptDialog::resend(address, Rc::downgrade(self), decision);
            return self.page.client.event(ViewEvent::Dialog(dialog));
        }
        self.follow(decision);
    }

    /// Goes there, unless a rule refuses.
    pub(super) fn follow(self: &Rc<Self>, decision: &webkit::NavigationPolicyDecision) {
        let Some(mut action) = decision.navigation_action() else {
            return decision.ignore();
        };
        let request = action.request();
        let Some(address) = request.as_ref().and_then(|request| request.uri()) else {
            return decision.ignore();
        };
        let is_click = action.is_user_gesture();
        let is_post = request
            .and_then(|request| request.http_method())
            .is_some_and(|method| method == "POST");
        // The view forgets the address that was asked for when a script starts to load another one.
        let is_for_page = self.asked.borrow().as_deref() == Some(address.as_str())
            || self.page.web.uri().is_some_and(|shown| shown == address);
        if is_for_page && !action.is_redirect() && self.is_echo(&address) {
            return decision.ignore();
        }
        let is_link = is_click && action.navigation_type() == webkit::NavigationType::LinkClicked;
        // Before the rules of the lists see it, and without the site ever receiving it.
        if let Some(cleaned) = self.filters.clean(&address)
            && (is_for_page || is_link)
            && !is_post
        {
            decision.ignore();
            if is_for_page && self.is_chosen() {
                return self.load(&cleaned);
            }
            // The engine would give at once an address that the browser asks for: a page could then hold it back, and stay
            // under the name of another site.
            return self.page.call(FOLLOW, &cleaned, "");
        }
        let is_reload = action.navigation_type() == webkit::NavigationType::Reload;
        if is_for_page && !is_post && !is_reload && self.is_inside_page(&address) {
            self.asked.take();
            decision.use_();
            return self.moved();
        }
        if is_for_page {
            let is_asked = self.asked.take().is_some();
            let navigation = Navigation {
                id: match &*self.current.borrow() {
                    Some(current) if action.is_redirect() && self.is_running.get() => current.id,
                    _ => next_id(),
                },
                url: address.into(),
                redirected: action.is_redirect(),
                by_user: is_asked || is_click,
                sends_form: is_post,
            };
            if self.start(navigation) {
                self.is_awaited.set(is_asked || self.is_awaited.get());
                decision.use_();
                if is_asked {
                    self.watch_start();
                }
            } else {
                decision.ignore();
            }
            return;
        }
        if self.is_unheard.get() {
            return decision.ignore();
        }
        let scheme = address.split(':').next().unwrap_or_default();
        if !SHOWN.iter().any(|shown| scheme.eq_ignore_ascii_case(shown))
            && !extensions::stays(&self.page, &address)
        {
            decision.ignore();
            return self.page.client.event(ViewEvent::OutsideLink(OutsideLink {
                from: self.page.address(),
                address: address.into(),
                by_user: is_click,
            }));
        }
        if is_click {
            self.follow_link();
        }
        self.doubtful.replace(Some(Doubtful {
            address: address.into(),
            is_click,
            sends_form: is_post,
        }));
        decision.use_();
    }

    /// Asks the browser. Returns false when it refuses.
    fn start(&self, navigation: Navigation) -> bool {
        self.is_unknown.set(false);
        self.is_unheard.set(false);
        self.unstarted.set(0);
        if !self.page.client.allow_navigation(&navigation) {
            return false;
        }
        self.filters.apply(&self.page, &navigation.url);
        self.is_running.set(true);
        self.error.set(None);
        self.current.replace(Some(navigation.clone()));
        self.page
            .client
            .event(ViewEvent::NavigationStarted(navigation));
        for request in self.early_questions.take() {
            self.asked(&request);
        }
        true
    }

    /// Of the page on screen.
    pub fn address(&self) -> String {
        self.page.address()
    }

    /// The pages that can ask for a password. The answer of the server and the first request of the page come from two
    /// processes, in any order: until the second one, the engine still gives the page before.
    pub fn pages(&self) -> Vec<String> {
        let current = self.current.borrow();
        let opened = current
            .as_ref()
            .filter(|_| self.is_running.get())
            .map(|current| current.url.clone());
        let known = sign_in::known_page(&self.page.web);
        opened.into_iter().chain(known).collect()
    }

    pub fn asked(&self, request: &webkit::AuthenticationRequest) {
        if request.is_for_proxy() {
            // Without an answer, the browser itself gives up the whole page.
            self.is_awaited.set(false);
        }
        let pages = self.pages();
        if self.is_unknown.get() && sign_in::is_stranger(&pages, request) {
            return self.early_questions.borrow_mut().push(request.clone());
        }
        let request = SignInRequest::new(&pages, request);
        self.page.client.event(ViewEvent::SignIn(request));
    }

    fn id(&self) -> u64 {
        self.current
            .borrow()
            .as_ref()
            .map_or(0, |current| current.id)
    }

    /// The address that comes is the one of the user, or where it leads.
    fn is_chosen(&self) -> bool {
        self.asked.borrow().is_some()
            || self.is_awaited.get()
            || self.page.shown.borrow().is_empty()
    }

    /// Going there only scrolls the page on screen: the engine says nothing more about it.
    fn is_inside_page(&self, address: &str) -> bool {
        address
            .split_once('#')
            .is_some_and(|(page, _)| self.page.shown.borrow().split('#').next() == Some(page))
    }

    fn is_current(&self, address: &str) -> bool {
        self.current
            .borrow()
            .as_ref()
            .is_some_and(|current| current.url == address)
    }

    pub fn changed(self: &Rc<Self>, step: webkit::LoadEvent) {
        let address = self.page.web.uri().unwrap_or_default();
        if step == webkit::LoadEvent::Committed
            && (self.is_unknown.get() || self.is_usurped(&address))
        {
            // The engine asked nothing for it: it had kept the page, or it shows an empty one instead.
            let asked = self
                .doubtful
                .borrow()
                .as_ref()
                .map(|known| known.address.clone());
            let asked = asked.filter(|_| address == "about:blank");
            self.know(&asked.unwrap_or_else(|| address.to_string()));
        }
        match step {
            // The end of the one that failed, or that was given up.
            webkit::LoadEvent::Finished
                if self.cover.get() == Cover::Asked || self.is_lost.get() => {}
            webkit::LoadEvent::Finished if self.is_emptied() => self.open_again(&address),
            webkit::LoadEvent::Committed if self.is_outrun(&address) => {
                self.page.shown.replace(address.into());
                self.clear_away();
            }
            webkit::LoadEvent::Started => {
                if self.is_current(&address) {
                    // It comes after all.
                    self.is_lost.set(false);
                    self.unstarted.set(0);
                }
                // Those of a page that never came.
                self.early_questions.take();
                // The one before the empty page is only a script that has not stopped yet.
                let is_known = self.is_running.get()
                    && (self.is_current(&address) || self.cover.get() == Cover::Asked);
                self.is_unknown.set(!is_known);
            }
            // What the engine does, without a word, of an address whose port is not for pages.
            webkit::LoadEvent::Committed
                if address == "about:blank"
                    && self.is_running.get()
                    && !self.is_current(&address) =>
            {
                self.cover(&self.target(), LoadError::Other);
            }
            webkit::LoadEvent::Committed => {
                self.page.shown.replace(address.into());
                self.ask_again();
                if let Some(contents) = self.page.contents() {
                    contents.remove_all_style_sheets();
                    extensions::dress(&self.page, &contents);
                }
                self.is_awaited.set(false);
                if self.cover.get() == Cover::Asked {
                    self.emptied();
                }
                if !self.is_emptied() {
                    self.page.client.event(ViewEvent::ContentLoading {
                        id: self.id(),
                        is_error: self.cover.get() != Cover::None,
                    });
                }
            }
            webkit::LoadEvent::Finished => self.end(),
            _ => {}
        }
    }

    fn end(&self) {
        self.is_awaited.set(false);
        if self.is_running.replace(false) {
            self.cover.set(Cover::None);
            self.page.client.event(ViewEvent::NavigationCompleted {
                id: self.id(),
                error: self.error.take(),
            });
        }
    }

    /// The page that has started to load has this address.
    pub fn know(&self, address: &str) {
        if self.is_unknown.take() || self.is_usurped(address) {
            self.start_late(address);
        }
    }

    /// The page went somewhere by itself.
    fn start_late(&self, address: &str) {
        if self.is_awaited.get() && self.is_current(address) {
            return;
        }
        let known = self
            .doubtful
            .take()
            .filter(|known| known.address == address);
        let navigation = Navigation {
            id: next_id(),
            url: address.to_owned(),
            redirected: false,
            by_user: known.as_ref().is_some_and(|known| known.is_click),
            sends_form: known.is_some_and(|known| known.sends_form),
        };
        if self.is_awaited.take() && !navigation.by_user {
            return self.recover();
        }
        if !self.start(navigation) {
            self.is_running.set(false);
            self.page.web.stop_loading();
        }
    }

    /// The address given by the engine is not the same any more. It is the one of a page that is only asked
    /// for, or the one of a page that moves by itself.
    pub fn moved(&self) {
        let address: String = self.page.web.uri().map(Into::into).unwrap_or_default();
        let is_coming = self.asked.borrow().is_some()
            || self.is_running.get()
                && self.is_current(&address)
                && *self.page.shown.borrow() != address;
        if self.cover.get() == Cover::None && !is_coming && self.can_write(&address) {
            self.page.shown.replace(address.clone());
            self.page.client.event(ViewEvent::UrlChanged(address));
        }
    }

    /// A page only changes its address for another one of its site. The engine also gives the one of a page that is not there
    /// yet, after Back or a redirection: the page on the screen can still hold it back.
    fn can_write(&self, address: &str) -> bool {
        let shown = self.page.shown.borrow();
        let site = |address: &str| {
            let address = Url::parse(address).ok()?;
            let host = address.host_str().map(str::to_owned);
            Some((address.scheme().to_owned(), host, address.port()))
        };
        if shown.is_empty() {
            address == "about:blank"
        } else {
            site(&shown) == site(address)
        }
    }

    pub fn failed(self: &Rc<Self>, address: &str, error: &glib::Error) {
        if errors::is_stop(error) {
            if self.cover.get() == Cover::Asked {
                // The empty page has taken its place.
            } else if self.is_held_back(address, error) {
                self.wait_a_little();
            } else if self.is_running.get() && self.is_current(address) {
                self.error.set(Some(LoadError::Other));
            }
            return;
        }
        if errors::is_refused_by_filters(error) {
            // The engine stopped without a word: the browser chooses what to do with a plain address.
            if self.filters.wants_encryption(address) {
                return self.start_late(address);
            }
            self.filters.page_blocked(&self.page, address);
        }
        self.cover(address, errors::read(error));
    }
}
