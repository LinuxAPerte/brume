//! Proposes to stay signed in on a site, at the moment when the user signs in: Brume forgets the others when it closes.

use std::collections::BTreeSet;

use url::Url;

use super::App;
use crate::privacy::site::site_of;

#[derive(Default)]
pub struct Staying {
    pub site: Option<String>,
    /// Those that the user does not want to keep. Asked again after the next start.
    refused: BTreeSet<String>,
}

impl App {
    /// Whether something can stay for the next start. The key of what is written needs a safe place, which not every Linux
    /// has.
    pub(super) fn can_keep(&self) -> bool {
        #[cfg(windows)]
        {
            true
        }
        #[cfg(not(windows))]
        {
            self.cookies.is_safe
        }
    }

    /// A form with a password was sent in the page with this number.
    pub(super) fn signs_in(&mut self, page: i64) {
        let mut tabs = self.tabs.iter();
        let Some(tab) = tabs.find(|tab| tab.extension_id == Some(page)) else {
            return;
        };
        let can_keep = self.can_keep() && self.settings.forget_sites;
        if !can_keep || tab.bubble.is_some() || self.veils(tab) {
            return;
        }
        let site = Url::parse(&tab.url).ok().and_then(|url| site_of(&url));
        self.staying.site = site.filter(|site| {
            !self.settings.kept_sites.contains(site) && !self.staying.refused.contains(site)
        });
    }

    pub(super) fn answer_staying(&mut self, accepts: bool) {
        let Some(site) = self.staying.site.take() else {
            return;
        };
        if accepts {
            self.settings.kept_sites.insert(site);
            self.save_settings();
        } else {
            self.staying.refused.insert(site);
        }
    }
}
