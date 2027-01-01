//! Bubbles: a tab apart from the others, to give a page something private. Its only way out is a relay
//! that is cut just before the user types or pastes anything, and that never opens again.

use std::{cell::Cell, net::ToSocketAddrs, rc::Rc};

use serde_json::{Value, json};
use url::Url;

use super::{
    App,
    queue::Queue,
    tab::{Tab, TabId},
};
use crate::{
    engine::environment::{Environment, Proxy},
    network::relay::Relay,
    platform::{Error, Result},
};

/// Hosts shown to the user. A page could invent as many as it wants.
const MAX_REFUSED: usize = 20;

/// The link between a bubble and the network, shared with what receives the keys of its view.
pub struct Wire {
    relay: Relay,
    is_cut: Cell<bool>,
    queue: Rc<Queue>,
}

pub struct Bubble {
    pub wire: Rc<Wire>,
    /// Its cookies and its files are only its own, and disappear with it.
    pub environment: Environment,
    /// Hosts that the page tried to reach after the cut.
    refused: Vec<(String, u32)>,
    /// The engine that made it is gone, and maybe the proxy of its time too.
    is_over: bool,
}

impl Wire {
    pub fn is_cut(&self) -> bool {
        self.is_cut.get()
    }

    /// Nothing that the page sends leaves any more when this function returns.
    pub fn cut(&self) {
        if !self.is_cut.replace(true) {
            self.relay.cut();
            // The interface is drawn again.
            self.queue.then(|_| {});
        }
    }
}

impl Bubble {
    pub fn state(&self) -> Value {
        json!({ "cut": self.wire.is_cut(), "refused": self.refused })
    }
}

impl Tab {
    /// The page on screen has another address. Once its bubble is cut, it could write there what the user
    /// typed, and the address would leave with a copy of the tab or a new bubble.
    pub fn follow(&mut self, url: String) {
        let page = |url: &str| url.split('#').next().unwrap_or_default().to_owned();
        if page(&url) != page(&self.url) {
            self.reader.leave();
        }
        if !self.is_cut() {
            self.url = url;
        }
    }

    /// Tells whether this is a bubble that lets nothing out any more.
    pub fn is_cut(&self) -> bool {
        let bubble = self.bubble.as_ref();
        bubble.is_some_and(|bubble| bubble.wire.is_cut())
    }
}

impl App {
    /// Opens the page of the active tab again, in a bubble.
    pub(super) fn open_bubble(&mut self) {
        let address = self
            .tabs
            .active()
            .and_then(|tab| Url::parse(tab.shown_url()).ok());
        self.open_in_bubble(address);
    }

    pub(super) fn open_in_bubble(&mut self, address: Option<Url>) {
        let is_page = |address: &Url| matches!(address.scheme(), "http" | "https");
        let Some(address) = address.filter(is_page) else {
            return self.toast("bubble-needs-page");
        };
        let opener = self.tabs.active_id();
        let index = opener.and_then(|id| self.tabs.position_after(id));
        let id = self.tabs.add(super::tab::Kind::Page, index).id;
        self.tabs.arrange();
        match self.blow(id) {
            Ok(bubble) => {
                if let Some(tab) = self.tabs.get_mut(id) {
                    tab.opener = opener;
                    tab.bubble = Some(bubble);
                }
                self.open(id, &address);
                self.select_tab(id);
            }
            Err(_) => {
                self.tabs.close(id);
                self.toast("bubble-failed");
            }
        }
    }

    fn blow(&self, id: TabId) -> Result<Bubble> {
        let engine = self.engine.environment().ok_or(Error::empty())?;
        let next = if self.settings.mullvad {
            let proxy = (self.settings.proxy_host.as_str(), self.settings.proxy_port);
            Some(proxy.to_socket_addrs()?.next().ok_or(Error::empty())?)
        } else {
            None
        };
        let remote = self.queue.remote();
        let relay = Relay::start(next, move |host| {
            remote.run(move |app| app.wire_refused(id, host));
        })?;
        let environment = engine.bubble(&Proxy {
            host: "127.0.0.1".to_owned(),
            port: relay.port(),
        })?;
        Ok(Bubble {
            wire: Rc::new(Wire {
                relay,
                is_cut: Cell::new(false),
                queue: self.queue.clone(),
            }),
            environment,
            refused: Vec::new(),
            is_over: false,
        })
    }

    /// Nothing goes on through the way out that a bubble had with the engine before.
    pub(super) fn end_bubbles(&mut self) {
        for bubble in self.tabs.iter_mut().filter_map(|tab| tab.bubble.as_mut()) {
            bubble.wire.cut();
            bubble.is_over = true;
        }
    }

    /// Gives a tab that comes back a bubble of the new engine. The page starts again from the address that it
    /// had before the cut: nothing that the user wrote is left in it.
    pub(super) fn renew_bubble(&mut self, id: TabId) -> Result<()> {
        let bubble = self.tabs.get(id).and_then(|tab| tab.bubble.as_ref());
        if !bubble.is_some_and(|bubble| bubble.is_over) {
            return Ok(());
        }
        let bubble = self.blow(id)?;
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.bubble = Some(bubble);
        }
        Ok(())
    }

    /// The page is about to receive something of the user that no key announced.
    pub(super) fn cut_before_giving(&self, id: TabId) {
        if let Some(bubble) = self.tabs.get(id).and_then(|tab| tab.bubble.as_ref()) {
            bubble.wire.cut();
        }
    }

    pub(super) fn cut_wire(&mut self) {
        let bubble = self.tabs.active().and_then(|tab| tab.bubble.as_ref());
        if let Some(bubble) = bubble {
            bubble.wire.cut();
        }
    }

    pub(super) fn is_wire_cut(&self) -> bool {
        self.tabs.active().is_some_and(Tab::is_cut)
    }

    fn wire_refused(&mut self, id: TabId, host: String) {
        let bubble = self.tabs.get_mut(id).and_then(|tab| tab.bubble.as_mut());
        let Some(Bubble { refused, .. }) = bubble else {
            return;
        };
        if let Some((_, count)) = refused.iter_mut().find(|(known, _)| *known == host) {
            *count = count.saturating_add(1);
        } else if refused.len() < MAX_REFUSED {
            refused.push((host, 1));
        }
    }
}
