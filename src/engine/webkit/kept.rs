//! The cookies that outlive the browser. The engine writes none of them: the browser does it, for the sites that the
//! user chose.

use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use gtk::glib;
use serde::{Deserialize, Serialize};

use super::environment::Environment;

/// Time left to the engine to give its cookies while the browser closes.
const PATIENCE: Duration = Duration::from_secs(1);

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptCookie {
    /// Begins with a dot when the subdomains receive it too.
    pub domain: String,
    path: String,
    name: String,
    value: String,
    /// In seconds since 1970. Without it, the cookie ends with the browser, unless its site is kept.
    expires: Option<i64>,
    is_secure: bool,
    /// The scripts of the page cannot read it.
    is_http_only: bool,
    same_site: Option<Strictness>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Strictness {
    Lax,
    Strict,
}

impl KeptCookie {
    fn read(cookie: &mut soup::Cookie) -> Option<Self> {
        Some(Self {
            domain: cookie.domain()?.into(),
            path: cookie.path()?.into(),
            name: cookie.name()?.into(),
            value: cookie.value()?.into(),
            expires: cookie.expires().map(|date| date.to_unix()),
            is_secure: cookie.is_secure(),
            is_http_only: cookie.is_http_only(),
            same_site: match cookie.same_site_policy() {
                soup::SameSitePolicy::Lax => Some(Strictness::Lax),
                soup::SameSitePolicy::Strict => Some(Strictness::Strict),
                _ => None,
            },
        })
    }

    fn written(&self) -> Option<soup::Cookie> {
        let mut cookie = soup::Cookie::new(&self.name, &self.value, &self.domain, &self.path, -1);
        if let Some(expires) = self.expires {
            cookie.set_expires(&glib::DateTime::from_unix_utc(expires).ok()?);
        }
        cookie.set_secure(self.is_secure);
        cookie.set_http_only(self.is_http_only);
        cookie.set_same_site_policy(match self.same_site {
            None => soup::SameSitePolicy::None,
            Some(Strictness::Lax) => soup::SameSitePolicy::Lax,
            Some(Strictness::Strict) => soup::SameSitePolicy::Strict,
        });
        Some(cookie)
    }
}

impl Environment {
    pub fn when_cookies_change(&self, changed: impl Fn() + 'static) {
        if let Some(manager) = self.session().cookie_manager() {
            manager.connect_changed(move |_| changed());
        }
    }

    /// Those of every site. `done` is not called when the engine does not give them.
    pub fn every_cookie(&self, done: impl FnOnce(Vec<KeptCookie>) + 'static) {
        let Some(manager) = self.session().cookie_manager() else {
            return;
        };
        glib::spawn_future_local(async move {
            if let Ok(mut cookies) = manager.all_cookies_future().await {
                done(cookies.iter_mut().filter_map(KeptCookie::read).collect());
            }
        });
    }

    /// The same, for a browser that is about to stop the engine.
    pub fn every_cookie_now(&self) -> Option<Vec<KeptCookie>> {
        let found = Rc::new(RefCell::new(None));
        let given = found.clone();
        self.every_cookie(move |cookies| {
            given.replace(Some(cookies));
        });
        // What happens meanwhile waits in the queue of the browser.
        let end = Instant::now() + PATIENCE;
        glib::timeout_add_local_once(PATIENCE, || {});
        while found.borrow().is_none() && Instant::now() < end {
            glib::MainContext::default().iteration(true);
        }
        found.take()
    }

    /// Gives these cookies to an engine that has none, then calls `done`.
    pub fn put_back(&self, cookies: &[KeptCookie], done: impl FnOnce() + 'static) {
        let cookies: Vec<_> = cookies.iter().filter_map(KeptCookie::written).collect();
        let manager = self.session().cookie_manager();
        glib::spawn_future_local(async move {
            for cookie in &cookies {
                if let Some(manager) = &manager {
                    // The site only asks the user to sign in again when this fails.
                    let _ = manager.add_cookie_future(cookie).await;
                }
            }
            done();
        });
    }
}
