//! The veil: the window stays on the screen of the user, and is missing from what the other programs can
//! see of it, such as a shared screen, a recording or a screenshot. The user draws it with a key, or chooses
//! sites that are always behind it.

use std::collections::BTreeSet;

use serde::Serialize;
use url::Url;

use super::{App, tab::Tab};
use crate::privacy::site::site_of;

pub(super) const VEIL_TIMER: usize = 8;
/// Time left to the page of a site to leave the screen before the veil goes.
const DELAY: u32 = 500;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reason {
    /// The user asked for it, whatever the page is.
    Window,
    /// The page belongs to one of the chosen sites.
    Site,
}

#[derive(Default)]
pub struct Veil {
    is_wanted: bool,
    is_drawn: bool,
    /// Its end is near. What happens meanwhile does not put it off.
    is_ending: bool,
}

impl Veil {
    pub fn is_drawn(&self) -> bool {
        self.is_drawn
    }
}

/// A page is behind the veil as soon as it is asked for, and until another one has taken its place.
fn is_veiled(tab: &Tab, sites: &BTreeSet<String>) -> bool {
    let next = tab.target.as_ref().map(|target| &target.url);
    let mut addresses = [Some(&tab.url), next].into_iter().flatten();
    addresses.any(|address| is_in(address, sites))
}

pub(super) fn is_in(address: &str, sites: &BTreeSet<String>) -> bool {
    let site = Url::parse(address).ok().and_then(|url| site_of(&url));
    site.is_some_and(|site| sites.contains(&site))
}

impl App {
    pub(super) fn veil_reason(&self) -> Option<Reason> {
        if self.veil.is_wanted {
            return Some(Reason::Window);
        }
        let is_chosen = self.tabs.active().is_some_and(|tab| self.veils(tab));
        is_chosen.then_some(Reason::Site)
    }

    pub(super) fn veils(&self, tab: &Tab) -> bool {
        is_veiled(tab, &self.settings.veiled_sites)
    }

    /// Whether a shared screen would show the name of a page that the user hides. Under the veil, it shows nothing.
    pub(super) fn hides_name_of(&self, address: &str) -> bool {
        self.veil_reason().is_none() && is_in(address, &self.settings.veiled_sites)
    }

    /// The name of a group, unless it is the one of a hidden site.
    pub(super) fn name_to_show<'a>(&self, name: &'a str) -> &'a str {
        let is_hidden = self.veil_reason().is_none() && self.settings.veiled_sites.contains(name);
        if is_hidden { "" } else { name }
    }

    pub(super) fn toggle_veil(&mut self) {
        self.veil.is_wanted = !self.veil.is_wanted;
        let is_wanted = self.veil.is_wanted;
        self.follow_veil();
        if is_wanted == self.veil.is_wanted {
            self.toast(match (is_wanted, self.veil_reason()) {
                (true, _) => "veil-on",
                (false, Some(_)) => "veil-stays",
                (false, None) => "veil-off",
            });
        }
    }

    /// Called before anything new is shown.
    pub(super) fn follow_veil(&mut self) {
        let is_needed = self.veil_reason().is_some();
        self.veil.is_ending &= !is_needed;
        if is_needed && !self.veil.is_drawn {
            if self.window.set_captured(false).is_ok() {
                self.veil.is_drawn = true;
                // The picture is another window, which the shared screens still see.
                self.uncover();
            } else {
                self.veil.is_wanted = false;
                self.toast("veil-failed");
            }
        } else if !is_needed && self.veil.is_drawn && !self.veil.is_ending {
            self.veil.is_ending = true;
            self.window.set_timer(VEIL_TIMER, DELAY);
        }
        self.veil_lists();
    }

    /// The lists of a page are windows of the engine, which Brume has no right to hide.
    fn veil_lists(&mut self) {
        let in_page = self.veil.is_drawn;
        let Some(tab) = self.tabs.active_mut() else {
            return;
        };
        if tab.lists_in_page != in_page {
            tab.lists_in_page = in_page;
            if let Some(number) = tab.extension_id {
                self.blocker.draw_lists(number, None, in_page);
            }
        }
    }

    pub(super) fn lift_veil(&mut self) {
        self.window.stop_timer(VEIL_TIMER);
        self.veil.is_ending = false;
        if self.veil_reason().is_none() && self.window.set_captured(true).is_ok() {
            self.veil.is_drawn = false;
            self.veil_lists();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::opening::Target;
    use crate::app::tab::Kind;

    #[test]
    fn a_page_is_veiled_before_it_arrives_and_until_it_is_replaced() {
        let sites = BTreeSet::from(["example.org".to_owned()]);
        let mut tab = Tab::new(1, Kind::Page);
        tab.url = "https://example.com/".into();
        assert!(!is_veiled(&tab, &sites));
        tab.target = Some(Target::chosen("https://www.example.org/account".into()));
        assert!(is_veiled(&tab, &sites));
        tab.url = "https://www.example.org/account".into();
        tab.target = Some(Target::chosen("https://example.com/".into()));
        assert!(is_veiled(&tab, &sites));
        tab.target = None;
        tab.url = "https://notexample.org/".into();
        assert!(!is_veiled(&tab, &sites));
    }
}
