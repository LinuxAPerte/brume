//! What the interface knows of the page in front.

use serde_json::{Value, json};

use super::{App, cut, without_credentials};
use crate::{
    app::{bubble::Bubble, questions::origin_of},
    privacy::site::site_of,
};

impl App {
    pub(super) fn page_state(&self) -> Value {
        let Some(tab) = self.tabs.active() else {
            return Value::Null;
        };
        let shown_url = tab.shown_url();
        let site = url::Url::parse(shown_url)
            .ok()
            .and_then(|url| site_of(&url));
        let origin = origin_of(shown_url);
        let has = |sites: &std::collections::BTreeSet<String>| {
            site.as_ref().is_some_and(|site| sites.contains(site))
        };
        #[cfg(windows)]
        let can_add = self.offers_extension(tab);
        #[cfg(not(windows))]
        let can_add = false;
        json!({
            "tab": tab.id,
            "kind": tab.kind,
            "url": cut(&without_credentials(shown_url)),
            "title": cut(tab.shown_title()),
            "site": site,
            "origin": origin,
            "connection": Self::connection(tab),
            "loading": tab.loading,
            "painted": tab.has_content() && tab.picture().is_none(),
            "picture": tab.picture(),
            "problem": tab.problem,
            "readable": tab.reader.is_possible,
            "reading": tab.reader.is_shown(),
            "extension": can_add,
            "canGoBack": tab.can_go_back || self.covers_page(tab) || self.before_settings(tab).is_some(),
            "canGoForward": tab.can_go_forward,
            "zoom": (tab.zoom * 100.0).round(),
            "blocked": tab.blocked_total,
            "blockedHosts": tab.blocked,
            "blockerOff": has(&self.settings.unblocked_sites),
            "kept": !self.settings.forget_sites || has(&self.settings.kept_sites),
            "veiled": has(&self.settings.veiled_sites),
            "turbo": has(&self.settings.turbo_sites),
            "httpAllowed": has(&self.settings.http_sites),
            "permissions": origin.map(|origin| self.permissions_of(&origin)),
            "bookmark": self.bookmarks.find(shown_url).map(|bookmark| bookmark.id),
            "blockedWindow": tab.blocked_window,
            "sealed": tab.sealing.stopped,
            "bubble": tab.bubble.as_ref().map(Bubble::state),
            "found": self.outbox.found,
        })
    }
}
