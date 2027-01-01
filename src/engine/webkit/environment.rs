//! Starts the engine with the options chosen by the user.

use std::{
    cell::RefCell,
    path::Path,
    rc::{Rc, Weak},
};

use gtk::{gio, glib, prelude::*};

use super::{downloads, extensions, filters::Filters};
use crate::{
    engine::environment::{Options, Proxy},
    platform::{Error, Result, process, shell},
};

#[derive(Clone)]
pub struct Environment(Rc<Shared>);

struct Shared {
    context: webkit::WebContext,
    session: webkit::NetworkSession,
    filters: Rc<Filters>,
    is_proxied: bool,
    is_bubble: bool,
    exited: Rc<dyn Fn()>,
    /// Kept by the views: the engine has stopped once the last one is gone.
    alive: RefCell<Weak<Alive>>,
}

pub(super) struct Alive(Rc<dyn Fn()>);

impl Drop for Alive {
    fn drop(&mut self) {
        let exited = self.0.clone();
        glib::idle_add_local_once(move || exited());
    }
}

impl Environment {
    /// Starts the engine, then calls `created`. `exited` is called when the last view is gone.
    pub fn create(
        options: &Options,
        exited: impl Fn() + 'static,
        created: impl FnOnce(Result<Environment>) + 'static,
    ) -> Result<()> {
        // The engine itself would stop the whole program.
        if !process::can_isolate_pages() {
            return Err(Error::new(
                "bubblewrap cannot isolate the pages on this system (brume --allow-box)",
            ));
        }
        // The model of a web browser keeps the processes of the sites that were closed, up to thirty. The
        // engine has one model, and a context only reads it when it is made: the first one sets it.
        webkit::WebContext::new().set_cache_model(webkit::CacheModel::DocumentBrowser);
        let context = webkit::WebContext::new();
        let language = options.language.clone().unwrap_or_else(shell::language);
        context.set_preferred_languages(&[&language]);
        extensions::share(&context);
        let session = open_session(options.proxy.as_ref());
        created(Ok(Self(Rc::new(Shared {
            context,
            session,
            filters: Rc::default(),
            is_proxied: options.proxy.is_some(),
            is_bubble: false,
            exited: Rc::new(exited),
            alive: RefCell::default(),
        }))));
        Ok(())
    }

    /// The system replaces the engine together with its other programs, and tells nobody.
    pub fn on_newer_version(&self, _found: impl Fn() + 'static) {}

    /// The same engine for one tab, which shares nothing with the other ones and only knows `proxy`.
    pub fn bubble(&self, proxy: &Proxy) -> Result<Environment> {
        // The relay goes straight to the sites: it would show the address that this proxy hides.
        if !self.0.is_proxied && has_system_proxy() {
            return Err(Error::new("the relay cannot use the proxy of the system"));
        }
        Ok(Self(Rc::new(Shared {
            context: self.0.context.clone(),
            session: open_session(Some(proxy)),
            filters: self.0.filters.clone(),
            is_proxied: true,
            is_bubble: true,
            exited: Rc::new(|| {}),
            alive: RefCell::default(),
        })))
    }

    pub fn version(&self) -> String {
        installed_version().unwrap_or_default()
    }

    pub(super) fn context(&self) -> &webkit::WebContext {
        &self.0.context
    }

    pub(super) fn session(&self) -> &webkit::NetworkSession {
        &self.0.session
    }

    pub(super) fn filters(&self) -> &Rc<Filters> {
        &self.0.filters
    }

    pub(super) fn is_proxied(&self) -> bool {
        self.0.is_proxied
    }

    /// Made by [`Self::bubble`].
    pub(super) fn is_bubble(&self) -> bool {
        self.0.is_bubble
    }

    pub(super) fn alive(&self) -> Rc<Alive> {
        let mut alive = self.0.alive.borrow_mut();
        alive.upgrade().unwrap_or_else(|| {
            let new = Rc::new(Alive(self.0.exited.clone()));
            *alive = Rc::downgrade(&new);
            new
        })
    }
}

fn has_system_proxy() -> bool {
    let resolver = gio::ProxyResolver::default();
    let known = resolver.lookup("https://example.com", gio::Cancellable::NONE);
    !known.is_ok_and(|proxies| proxies.iter().all(|proxy| proxy == "direct://"))
}

/// Nothing of the pages is ever written: what the sites keep disappears with the session.
fn open_session(proxy: Option<&Proxy>) -> webkit::NetworkSession {
    let session = webkit::NetworkSession::new_ephemeral();
    session.set_tls_errors_policy(webkit::TLSErrorsPolicy::Fail);
    session.set_itp_enabled(true);
    if let Some(cookies) = session.cookie_manager() {
        cookies.set_accept_policy(webkit::CookieAcceptPolicy::NoThirdParty);
    }
    if let Some(data) = session.website_data_manager() {
        data.set_favicons_enabled(true);
    }
    if let Some(proxy) = proxy {
        // Without exception: when the proxy does not answer, nothing leaves.
        session.set_proxy_settings(
            webkit::NetworkProxyMode::Custom,
            Some(&webkit::NetworkProxySettings::new(
                Some(&address_of(proxy)),
                &[],
            )),
        );
    }
    downloads::listen(&session);
    session
}

/// With this scheme, the names of the sites are looked for by the proxy and never here.
fn address_of(Proxy { host, port }: &Proxy) -> String {
    if host.contains(':') && !host.starts_with('[') {
        format!("socks5://[{host}]:{port}")
    } else {
        format!("socks5://{host}:{port}")
    }
}

/// Nothing of the engine depends on the length of the path.
pub fn accepts_folder(_folder: &Path) -> bool {
    true
}

/// The program does not start without the engine, so there is always one here.
pub fn installed_version() -> Option<String> {
    Some(format!(
        "WebKitGTK {}.{}.{}",
        webkit::functions::major_version(),
        webkit::functions::minor_version(),
        webkit::functions::micro_version()
    ))
}
