//! Cookies brought from another browser. Those of the pages visited in Brume are left to the engine.

use std::collections::HashSet;

use webview2_com::{GetCookiesCompletedHandler, Microsoft::Web::WebView2::Win32::*};
use windows::core::{Interface, PCWSTR, Result};

use super::view::View;
use crate::{
    import::{Cookie, SameSite, journal::CookieKey},
    platform::text::wide,
};

impl View {
    /// Adds cookies to the profile of this view, but never changes the ones that it has. Then calls `done`
    /// with those that the engine has kept: it refuses some of them without an error.
    pub fn add_cookies(
        &self,
        cookies: Vec<Cookie>,
        done: impl FnOnce(Vec<CookieKey>) + 'static,
    ) -> Result<()> {
        let manager = self.cookie_manager()?;
        let adding = manager.clone();
        read_all(&manager, move |known| {
            // Without them, one of this browser could be replaced.
            let Ok(known) = known else {
                done(Vec::new());
                return Ok(());
            };
            let known: HashSet<_> = known.iter().filter_map(key).collect();
            let given = cookies.iter().filter_map(|cookie| {
                let key = CookieKey {
                    name: cookie.name.clone(),
                    host: cookie.host.clone(),
                    path: cookie.path.clone(),
                };
                (!known.contains(&key) && add(&adding, cookie).is_ok()).then_some(key)
            });
            let given: HashSet<_> = given.collect();
            read_all(&adding, move |present| {
                done(match present {
                    Ok(present) => {
                        let present = present.iter().filter_map(key);
                        present.filter(|key| given.contains(key)).collect()
                    }
                    Err(_) => given.into_iter().collect(),
                });
                Ok(())
            })
        })
    }

    pub fn remove_cookies(&self, keys: Vec<CookieKey>) -> Result<()> {
        let manager = self.cookie_manager()?;
        let removing = manager.clone();
        read_all(&manager, move |known| {
            let keys: HashSet<_> = keys.into_iter().collect();
            for cookie in known? {
                if key(&cookie).is_some_and(|key| keys.contains(&key)) {
                    // SAFETY: plain call on live objects.
                    let _ = unsafe { removing.DeleteCookie(&cookie) };
                }
            }
            Ok(())
        })
    }

    fn cookie_manager(&self) -> Result<ICoreWebView2CookieManager> {
        // SAFETY: plain calls on live objects.
        unsafe { self.raw().cast::<ICoreWebView2_2>()?.CookieManager() }
    }
}

fn read_all(
    manager: &ICoreWebView2CookieManager,
    done: impl FnOnce(Result<Vec<ICoreWebView2Cookie>>) -> Result<()> + 'static,
) -> Result<()> {
    let handler = GetCookiesCompletedHandler::create(Box::new(move |status, list| {
        done(status.and_then(|()| list.as_ref().map_or(Ok(Vec::new()), items)))
    }));
    // SAFETY: no address means every cookie of the profile.
    unsafe { manager.GetCookies(PCWSTR::null(), &handler) }
}

fn items(list: &ICoreWebView2CookieList) -> Result<Vec<ICoreWebView2Cookie>> {
    let mut count = 0;
    // SAFETY: the indexes are below the length of the list.
    unsafe {
        list.Count(&mut count)?;
        (0..count)
            .map(|index| list.GetValueAtIndex(index))
            .collect()
    }
}

fn key(cookie: &ICoreWebView2Cookie) -> Option<CookieKey> {
    Some(CookieKey {
        name: text!(cookie, Name).ok()?,
        host: text!(cookie, Domain).ok()?,
        path: text!(cookie, Path).ok()?,
    })
}

fn add(manager: &ICoreWebView2CookieManager, cookie: &Cookie) -> Result<()> {
    let [name, value, host, path] =
        [&cookie.name, &cookie.value, &cookie.host, &cookie.path].map(|text| wide(text));
    let same_site = match cookie.same_site {
        SameSite::None => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_NONE,
        SameSite::Lax => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_LAX,
        SameSite::Strict => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_STRICT,
    };
    // SAFETY: the texts are zero-terminated and copied by the call.
    unsafe {
        let new = manager.CreateCookie(
            PCWSTR(name.as_ptr()),
            PCWSTR(value.as_ptr()),
            PCWSTR(host.as_ptr()),
            PCWSTR(path.as_ptr()),
        )?;
        new.SetExpires(cookie.expires as f64)?;
        new.SetIsSecure(cookie.is_secure)?;
        new.SetIsHttpOnly(cookie.is_http_only)?;
        new.SetSameSite(same_site)?;
        manager.AddOrUpdateCookie(&new)
    }
}
