//! The views that are open, to find the one that belongs to an object of the engine.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use gtk::gio;
use serde_json::json;
use webkit::prelude::*;

use super::{downloads::Files, extensions::Own, filters::Applied, view::WORLD};
use crate::engine::ViewClient;

/// Time that the scripts of a page can take to let the engine follow a press.
const PRESS_AGE: Duration = Duration::from_secs(1);

/// Where the user pressed last. Without an origin, the site that asks for a link is not known.
#[derive(Default, serde::Deserialize)]
pub(super) struct Press {
    pub origin: String,
    /// The link gives a file to save.
    pub saves: bool,
}

/// A page and what the browser added to it.
pub(super) struct Page {
    /// Grows with each new view.
    pub id: i64,
    pub web: webkit::WebView,
    pub client: Rc<dyn ViewClient>,
    pub applied: Cell<Applied>,
    /// The user wrote in one of its frames.
    pub is_written: Cell<bool>,
    /// The user did something in one of its frames, which would not come back with the page.
    pub is_unique: Cell<bool>,
    /// The extensions know it: it is not in a bubble.
    pub has_extensions: Cell<bool>,
    /// The extension whose own page the browser opened here.
    pub own: RefCell<Option<Own>>,
    /// Addresses of the documents that the engine received since this page arrived, those of its frames.
    pub documents: RefCell<Vec<String>>,
    /// Address of the page on screen, even while the engine already gives the next one.
    pub shown: RefCell<String>,
    pub files: Rc<Files>,
    pressed: Cell<Option<(Instant, Press)>>,
    /// Sites of its frames, which the blocker only knows by their position here.
    sites: RefCell<Vec<String>>,
}

thread_local! {
    static PAGES: RefCell<Vec<Rc<Page>>> = const { RefCell::new(Vec::new()) };
    static LAST_ID: Cell<i64> = const { Cell::new(0) };
}

impl Page {
    pub fn open(web: &webkit::WebView, client: &Rc<dyn ViewClient>) -> Rc<Self> {
        let id = LAST_ID.get() + 1;
        LAST_ID.set(id);
        let page = Rc::new(Self {
            id,
            web: web.clone(),
            client: client.clone(),
            applied: Cell::default(),
            is_written: Cell::default(),
            is_unique: Cell::default(),
            has_extensions: Cell::default(),
            own: RefCell::default(),
            documents: RefCell::default(),
            shown: RefCell::default(),
            files: Rc::default(),
            pressed: Cell::default(),
            sites: RefCell::default(),
        });
        PAGES.with_borrow_mut(|pages| pages.push(page.clone()));
        page
    }

    /// Address of the page on screen: the one of who speaks. The engine can already give the next one.
    pub fn address(&self) -> String {
        self.shown.borrow().clone()
    }

    /// Whether the engine received this document for the page or for one of its frames.
    pub fn has_opened(&self, address: &str) -> bool {
        let whole = |address: &str| address.split('#').next().unwrap_or_default().to_owned();
        let documents = self.documents.borrow();
        documents.iter().any(|known| whole(known) == whole(address))
    }

    /// The engine knows that the visit comes from the page, and `options` are the other values of `function`.
    pub fn call(&self, function: &str, address: &str, options: &str) {
        let script = format!("{function}({}{options})", json!(address));
        let (world, stop) = (Some(WORLD), gio::Cancellable::NONE);
        self.web
            .evaluate_javascript(&script, world, None, stop, |_| {});
    }

    /// `then` is called once the page has ended what it was doing, whatever it answers.
    pub fn ask(&self, then: impl FnOnce() + 'static) {
        let (world, stop) = (Some(WORLD), gio::Cancellable::NONE);
        self.web
            .evaluate_javascript("0", world, None, stop, |_| then());
    }

    pub fn press(&self, press: Option<Press>) {
        self.pressed.set(press.map(|press| (Instant::now(), press)));
    }

    /// The press that has just asked for something. An older one must not pass for it: some frames say nothing.
    pub fn take_press(&self) -> Press {
        let press = self.pressed.take();
        let recent = press.filter(|(time, _)| time.elapsed() < PRESS_AGE);
        recent.map(|(_, press)| press).unwrap_or_default()
    }

    pub fn close(web: &webkit::WebView) {
        PAGES.with_borrow_mut(|pages| pages.retain(|page| page.web != *web));
    }

    pub fn of(web: &webkit::WebView) -> Option<Rc<Self>> {
        PAGES.with_borrow(|pages| pages.iter().find(|page| page.web == *web).cloned())
    }

    pub fn with_id(id: i64) -> Option<Rc<Self>> {
        PAGES.with_borrow(|pages| pages.iter().find(|page| page.id == id).cloned())
    }

    pub fn all() -> Vec<Rc<Self>> {
        PAGES.with_borrow(Clone::clone)
    }

    pub fn number_of(&self, site: String) -> usize {
        let mut sites = self.sites.borrow_mut();
        sites
            .iter()
            .position(|known| *known == site)
            .unwrap_or_else(|| {
                sites.push(site);
                sites.len() - 1
            })
    }

    pub fn site(&self, number: usize) -> Option<String> {
        self.sites.borrow().get(number).cloned()
    }

    /// Style sheets, scripts and filters of this page only.
    pub fn contents(&self) -> Option<webkit::UserContentManager> {
        self.web.user_content_manager()
    }
}
