//! Cookies brought from another browser. Those of the pages visited in Brume are left to the engine.

use std::collections::HashSet;

use gtk::glib;

use super::view::View;
use crate::{
    import::{Cookie, SameSite, journal::CookieKey},
    platform::{Error, Result},
};

impl View {
    /// Adds cookies to those of the pages, but never changes the ones that are there. Then calls `done`
    /// with those that the engine has kept: it refuses some of them without an error.
    pub fn add_cookies(
        &self,
        cookies: Vec<Cookie>,
        done: impl FnOnce(Vec<CookieKey>) + 'static,
    ) -> Result<()> {
        let manager = self.cookie_manager()?;
        glib::spawn_future_local(async move {
            // Without them, one of this browser could be replaced.
            let Ok(known) = manager.all_cookies_future().await else {
                return done(Vec::new());
            };
            let known: HashSet<_> = known.into_iter().filter_map(key).collect();
            let mut given = HashSet::new();
            for cookie in &cookies {
                let key = CookieKey {
                    name: cookie.name.clone(),
                    host: cookie.host.clone(),
                    path: cookie.path.clone(),
                };
                if known.contains(&key) {
                    continue;
                }
                if let Some(cookie) = written(cookie)
                    && manager.add_cookie_future(&cookie).await.is_ok()
                {
                    given.insert(key);
                }
            }
            let present = manager.all_cookies_future().await.unwrap_or_default();
            let present = present.into_iter().filter_map(key);
            done(present.filter(|key| given.contains(key)).collect());
        });
        Ok(())
    }

    pub fn remove_cookies(&self, keys: Vec<CookieKey>) -> Result<()> {
        let manager = self.cookie_manager()?;
        glib::spawn_future_local(async move {
            let keys: HashSet<_> = keys.into_iter().collect();
            for cookie in manager.all_cookies_future().await.unwrap_or_default() {
                if key(cookie.clone()).is_some_and(|key| keys.contains(&key)) {
                    let _ = manager.delete_cookie_future(&cookie).await;
                }
            }
        });
        Ok(())
    }

    fn cookie_manager(&self) -> Result<webkit::CookieManager> {
        self.session().cookie_manager().ok_or_else(Error::empty)
    }
}

fn key(mut cookie: soup::Cookie) -> Option<CookieKey> {
    Some(CookieKey {
        name: cookie.name()?.into(),
        host: cookie.domain()?.into(),
        path: cookie.path()?.into(),
    })
}

fn written(cookie: &Cookie) -> Option<soup::Cookie> {
    // Without a duration, it would end with the session: the date is set below.
    let mut written =
        soup::Cookie::new(&cookie.name, &cookie.value, &cookie.host, &cookie.path, -1);
    written.set_expires(&glib::DateTime::from_unix_utc(cookie.expires).ok()?);
    written.set_secure(cookie.is_secure);
    written.set_http_only(cookie.is_http_only);
    written.set_same_site_policy(match cookie.same_site {
        SameSite::None => soup::SameSitePolicy::None,
        SameSite::Lax => soup::SameSitePolicy::Lax,
        SameSite::Strict => soup::SameSitePolicy::Strict,
    });
    Some(written)
}
