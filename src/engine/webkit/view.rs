//! One web view: a page, the interface, or what stands for the hidden page of the blocker.

use std::{
    cell::{Cell, OnceCell},
    path::Path,
    rc::Rc,
};

use gtk::gio;
use webkit::prelude::*;

use super::{
    blocker::Blocker,
    create, dialogs,
    environment::{Alive, Environment},
    extensions,
    find::Finder,
    listeners, look,
    navigation::Journey,
    reading,
    requests::Popup,
    views::Page,
};
use crate::{
    engine::{ViewClient, view::Role},
    platform::{Error, Result, window::ViewHost},
};

/// Name of the world of the scripts of the browser, that a page can neither see nor change.
pub(super) const WORLD: &str = "brume";

enum Kind {
    Interface(webkit::WebView),
    /// Created when it opens its first address, or received from the page that opened its window.
    Page(OnceCell<Opened>),
    /// The small window of an extension, once it opens its page.
    Small(OnceCell<webkit::WebView>),
    Blocker(Rc<Blocker>),
}

struct Opened {
    web: webkit::WebView,
    journey: Rc<Journey>,
    finder: Option<Finder>,
}

pub struct View {
    kind: Kind,
    environment: Environment,
    client: Rc<dyn ViewClient>,
    pub(super) is_visible: Cell<bool>,
    pub(super) is_drawn: Cell<bool>,
    // Dropped after the view that it holds.
    pub(super) host: ViewHost,
    _alive: Rc<Alive>,
}

impl View {
    /// Creates a view inside `host`, then calls `created`.
    pub fn create(
        environment: &Environment,
        host: ViewHost,
        role: Role,
        _scale: Option<f64>,
        client: Rc<dyn ViewClient>,
        created: impl FnOnce(Result<View>) + 'static,
    ) -> Result<()> {
        let kind = match role {
            Role::Interface(source) => {
                let web = create::interface(source, &client);
                host.hold(&web);
                Kind::Interface(web)
            }
            Role::Page { .. } => Kind::Page(OnceCell::new()),
            Role::Extension => Kind::Small(OnceCell::new()),
            Role::Blocker => Kind::Blocker(Blocker::new(environment.clone(), client.clone())),
        };
        created(Ok(Self {
            kind,
            environment: environment.clone(),
            client,
            is_visible: Cell::new(false),
            is_drawn: Cell::new(true),
            host,
            _alive: environment.alive(),
        }));
        Ok(())
    }

    fn prepare(&self, web: webkit::WebView) -> Opened {
        self.host.hold(&web);
        let page = Page::open(&web, &self.client);
        Blocker::observe(&page, self.environment.filters());
        look::watch(&page);
        reading::watch(&page, self.environment.filters());
        dialogs::quiet_frames(&page);
        extensions::enter(&page, &self.environment);
        Opened {
            journey: listeners::listen(&page, &self.environment),
            finder: Finder::new(&web, &self.client),
            web,
        }
    }

    pub(super) fn session(&self) -> &webkit::NetworkSession {
        self.environment.session()
    }

    fn opened(&self) -> Option<&Opened> {
        match &self.kind {
            Kind::Page(page) => {
                Some(page.get_or_init(|| self.prepare(create::page(&self.environment, None))))
            }
            _ => None,
        }
    }

    /// Creates the page before it opens anything.
    pub(super) fn prepare_page(&self) {
        self.opened();
    }

    pub(super) fn web(&self) -> Option<&webkit::WebView> {
        match &self.kind {
            Kind::Interface(web) => Some(web),
            Kind::Page(page) => page.get().map(|page| &page.web),
            Kind::Small(web) => web.get(),
            Kind::Blocker(_) => None,
        }
    }

    /// Shows the window that a page opened, and answers the questions that it asked meanwhile.
    pub(super) fn adopt(&self, popup: Popup) {
        let Kind::Page(page) = &self.kind else {
            return;
        };
        let page = page.get_or_init(|| self.prepare(popup.web.clone()));
        for (decision, kind) in popup.release() {
            if !listeners::decide(&page.journey, &decision, kind) {
                decision.use_();
            }
        }
    }

    pub fn navigate(&self, url: &str) -> Result<()> {
        match &self.kind {
            Kind::Interface(web) => web.load_uri(url),
            Kind::Page(_) => {
                if let Some(page) = self.opened() {
                    if let Some(page) = Page::of(&page.web) {
                        extensions::prepare(&page, url);
                    }
                    page.journey.open(url);
                }
            }
            // It only opens its first page: see `open_popup`.
            Kind::Small(_) => {}
            Kind::Blocker(blocker) => blocker.start(),
        }
        Ok(())
    }

    pub(super) fn client(&self) -> &Rc<dyn ViewClient> {
        &self.client
    }

    /// Opens the page of an extension in its small window. It is measured before it is seen: it needs a size meanwhile.
    pub(super) fn show_small(&self, address: &str) -> Option<()> {
        let Kind::Small(small) = &self.kind else {
            return None;
        };
        let web = extensions::open_window(&self.environment, &self.client, address)?;
        web.set_opacity(0.0);
        self.host.hold(&web);
        self.host.set_enabled(false);
        self.host.set_visible(true);
        small.set(web).ok()
    }

    /// When it `is_foreign`, the visit comes from the empty page of the view, which belongs to no site: the
    /// engine treats it like the link of another site.
    pub fn open(&self, url: &str, is_foreign: bool) -> Result<()> {
        match self.opened().filter(|_| is_foreign) {
            Some(page) => page.journey.replace(url),
            None => return self.navigate(url),
        }
        Ok(())
    }

    /// Address of the page on screen, not of the one that is being opened.
    pub fn url(&self) -> Option<String> {
        match &self.kind {
            Kind::Page(page) => Some(page.get()?.journey.address()).filter(|it| !it.is_empty()),
            _ => self.web()?.uri().map(Into::into),
        }
    }

    /// The pages that can ask for a password: the one being opened, before it is the one of `url`, then the one before.
    pub fn asking_pages(&self) -> Vec<String> {
        match &self.kind {
            Kind::Page(page) => page.get().map(|page| page.journey.pages()),
            _ => None,
        }
        .unwrap_or_default()
    }

    /// For what takes the place of the page that was coming.
    fn web_to_steer(&self) -> Option<&webkit::WebView> {
        if let Kind::Page(page) = &self.kind
            && let Some(page) = page.get()
        {
            page.journey.give_up();
        }
        self.web()
    }

    /// Goes to a page that the view knows, `step` pages away from the current one.
    pub fn go(&self, step: isize) {
        if let Some(web) = self.web_to_steer()
            && let Some(page) = web
                .back_forward_list()
                .and_then(|list| list.nth_item(step as i32))
        {
            web.go_to_back_forward_list_item(&page);
        }
    }

    pub fn back(&self) {
        if let Some(web) = self.web_to_steer() {
            web.go_back();
        }
    }

    pub fn forward(&self) {
        if let Some(web) = self.web_to_steer() {
            web.go_forward();
        }
    }

    pub fn reload(&self) {
        if let Some(web) = self.web_to_steer() {
            web.reload();
        }
    }

    pub fn stop(&self) {
        if let Some(web) = self.web_to_steer() {
            web.stop_loading();
        }
    }

    /// Lets the page ask for a confirmation. If it agrees, `ViewEvent::CloseRequested` follows.
    pub fn ask_to_close(&self) -> Result<()> {
        self.web().ok_or_else(Error::empty)?.try_close();
        Ok(())
    }

    pub fn exit_fullscreen(&self) {
        self.run("document.exitFullscreen()", Some(WORLD));
    }

    pub(super) fn run(&self, script: &str, world: Option<&str>) {
        if let Some(web) = self.web() {
            web.evaluate_javascript(script, world, None, gio::Cancellable::NONE, |_| {});
        }
    }

    pub fn set_muted(&self, muted: bool) {
        if let Some(web) = self.web() {
            web.set_is_muted(muted);
        }
    }

    pub fn set_zoom(&self, factor: f64) {
        if let Some(web) = self.web() {
            web.set_zoom_level(factor);
        }
    }

    pub fn finder(&self) -> Option<&Finder> {
        match &self.kind {
            Kind::Page(page) => page.get()?.finder.as_ref(),
            _ => None,
        }
    }

    pub fn print(&self) {
        if let Some(web) = self.web() {
            webkit::PrintOperation::new(web).run_dialog(self.host.window().as_ref());
        }
    }

    pub fn open_dev_tools(&self) {
        if let Some(inspector) = self.web().and_then(|web| web.inspector()) {
            inspector.show();
        }
    }

    /// Sends a message to the scripts of the view.
    pub fn post(&self, json: &str) {
        match &self.kind {
            Kind::Blocker(blocker) => blocker.receive(json),
            _ => self.run(&format!("chrome.webview.receive({json})"), None),
        }
    }

    /// Only used to send files to VirusTotal, which is not available here.
    pub fn post_bytes(&self, _bytes: &[u8], _json: &str) -> Result<()> {
        Err(Error::new("files cannot be sent on Linux yet"))
    }

    pub fn set_download_folder(&self, _folder: &Path) {}

    /// Loads the rules of the blocker, then calls `done` with their name.
    pub fn add_extension(
        &self,
        folder: &Path,
        done: impl FnOnce(Result<String>) + 'static,
    ) -> Result<()> {
        let Kind::Blocker(blocker) = &self.kind else {
            return Err(Error::empty());
        };
        blocker.load(folder, done);
        Ok(())
    }

    /// The engine has one process for each page, and none of its own.
    pub fn engine_process(&self) -> Option<u32> {
        None
    }
}

impl Drop for View {
    fn drop(&mut self) {
        if matches!(self.kind, Kind::Small(_)) {
            extensions::close_window();
        }
        if let Some(web) = self.web() {
            self.host.release();
            Page::close(web);
        }
    }
}
