//! What a tab would lose with its view, and that a look at its page does not tell: what the user did in the
//! pages before, how the page arrived, and whether it lives while nobody looks at it.

use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

use url::Url;

use crate::{
    engine::Navigation,
    privacy::{links, site::site_of},
};

/// A page that has just arrived still gives itself a title and an icon.
const SETTLED: Duration = Duration::from_secs(5);
/// Parameters of an address that a site often accepts only once. Those of a token are found by their name.
const SINGLE_USE: [&str; 5] = ["code", "nonce", "otp", "session_id", "ticket"];

#[derive(Default)]
pub struct Work {
    /// Sites where the user wrote something in this tab: the next page can wait for a code, or be the
    /// result of a payment.
    sites: BTreeSet<String>,
    /// Addresses that would not give the same page again.
    singles: BTreeSet<String>,
    arrival: Arrival,
    /// Site of this page, where the user wrote something.
    written_on: Option<String>,
    /// The extension was started again since the user wrote: nothing can tell whether the text is still there.
    is_text_unsure: bool,
    /// This page is one of the `singles`, even if its scripts changed its address.
    is_single: bool,
    /// The user wrote something in the page just before: this one can be the question of their bank.
    follows_text: bool,
    /// The user did something in a frame, which the page can have removed since.
    has_used_frame: bool,
    /// The page changed its title while it was hidden.
    is_alive: bool,
    since: Option<Instant>,
    /// The page has not changed its icon since the theme did. A hidden page only does it once it is shown.
    is_in_new_theme: bool,
}

/// The way of a page to the tab.
#[derive(Default)]
struct Arrival {
    navigation: u64,
    sends_form: bool,
    /// The last address is the one of the page.
    addresses: Vec<String>,
}

impl Arrival {
    /// The site gave something at an address on the way, and the page only shows the result.
    fn is_single(&self) -> bool {
        let Some((last, before)) = self.addresses.split_last() else {
            return false;
        };
        let Ok(last) = Url::parse(last) else {
            return false;
        };
        self.sends_form
            || before
                .iter()
                .filter_map(|address| Url::parse(address).ok())
                .any(|address| site_of(&address) == site_of(&last) && !leads_to(&address, &last))
    }
}

/// Tells whether both addresses name the same page: a site often completes the one that it is asked for.
fn leads_to(asked: &Url, given: &Url) -> bool {
    let asked = links::clean(asked);
    let is_kept = asked.query().is_none() || asked.query() == given.query();
    is_kept && given.path().contains(asked.path().trim_end_matches('/'))
}

fn is_for_one_use(url: &Url) -> bool {
    url.query_pairs()
        .any(|(name, _)| name.contains("token") || SINGLE_USE.contains(&&*name))
}

impl Work {
    pub fn navigation_started(&mut self, navigation: &Navigation) {
        if self.arrival.navigation != navigation.id {
            self.arrival = Arrival {
                navigation: navigation.id,
                ..Arrival::default()
            };
        }
        self.arrival.sends_form |= navigation.sends_form;
        self.arrival.addresses.push(navigation.url.clone());
    }

    pub fn page_arrived(&mut self, navigation: u64) {
        self.follows_text = self.written_on.is_some();
        self.sites.extend(self.written_on.take());
        self.is_single = self.arrival.navigation == navigation && self.arrival.is_single();
        if self.is_single {
            self.singles.extend(self.arrival.addresses.pop());
        }
        self.has_used_frame = false;
        self.is_text_unsure = false;
        self.is_alive = false;
        self.since = Some(Instant::now());
    }

    /// What concerns the page leaves with it, not what the user did on the sites of the tab.
    pub fn lose_view(&mut self) {
        let mut sites = std::mem::take(&mut self.sites);
        sites.extend(self.written_on.take());
        *self = Self {
            sites,
            singles: std::mem::take(&mut self.singles),
            ..Self::default()
        };
    }

    /// The user wrote something in this page. It can be gone since.
    pub fn is_written(&self) -> bool {
        self.written_on.is_some()
    }

    /// The scripts that watched the page are not heard any more.
    pub fn lose_scripts(&mut self) {
        self.is_text_unsure |= self.is_written();
    }

    pub fn may_hold_text(&self) -> bool {
        self.is_text_unsure
    }

    /// The user did something in the page at this address.
    pub fn note(&mut self, page: &str, is_written: bool, is_in_frame: bool) {
        if is_written {
            self.written_on = Url::parse(page).ok().and_then(|url| site_of(&url));
        }
        self.has_used_frame |= is_in_frame;
    }

    /// The title of a hidden page changed: it can be a message that arrives.
    pub fn title_changed(&mut self) {
        self.is_alive |= self.has_settled();
    }

    /// What the page changes from now on is news, not what it is.
    fn has_settled(&self) -> bool {
        self.since.is_some_and(|since| since.elapsed() > SETTLED)
    }

    pub fn theme_changed(&mut self) {
        self.is_in_new_theme = true;
    }

    /// Tells whether the icon that the page gives now is its own. Later, an icon counts messages.
    pub fn takes_icon(&mut self) -> bool {
        std::mem::take(&mut self.is_in_new_theme) || !self.has_settled()
    }

    /// The page is the answer to a form, or to an address used once: the engine would send it again to go back there.
    pub fn is_answer(&self) -> bool {
        self.is_single
    }

    /// Tells whether the view must stay, for a page at this address.
    pub fn needs_view(&self, url: &Url) -> bool {
        self.is_alive
            || self.follows_text
            || self.has_used_frame
            || self.is_single
            || self.singles.contains(url.as_str())
            || is_for_one_use(url)
            || site_of(url).is_some_and(|site| self.sites.contains(&site))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Opens a page through these addresses, and tells whether its view must stay.
    fn arrive(work: &mut Work, id: u64, sends_form: bool, way: &[&str]) -> bool {
        for (index, url) in way.iter().enumerate() {
            work.navigation_started(&Navigation {
                id,
                url: (*url).into(),
                redirected: index > 0,
                by_user: true,
                sends_form: sends_form && index == 0,
            });
        }
        work.page_arrived(id);
        work.needs_view(&Url::parse(way.last().unwrap()).unwrap())
    }

    #[test]
    fn a_page_that_its_address_does_not_give_again_keeps_its_view() {
        for (is_kept, sends_form, way) in [
            (false, false, &["https://example.com/news"] as &[_]),
            (true, true, &["https://example.com/pay"]),
            (
                true,
                true,
                &["https://example.com/pay", "https://example.com/thanks"],
            ),
            // The result of a payment, a link that works once.
            (
                true,
                false,
                &[
                    "https://example.com/back?id=7",
                    "https://example.com/thanks",
                ],
            ),
            (
                true,
                false,
                &["https://example.com/check/x1", "https://example.com/"],
            ),
            (true, false, &["https://example.com/check?token=1"]),
            (true, false, &["https://example.com/in?code=1&state=2"]),
            // The site only completes the address.
            (
                false,
                false,
                &["http://example.com/", "https://www.example.com/fr/"],
            ),
            (
                false,
                false,
                &[
                    "https://example.com/q/12",
                    "https://example.com/q/12/how-to",
                ],
            ),
            (
                false,
                false,
                &[
                    "https://example.com/x?utm_source=b",
                    "https://example.com/x",
                ],
            ),
            // A link that counts its visitors.
            (
                false,
                false,
                &["https://count.example/?to=7", "https://example.com/x"],
            ),
        ] {
            let mut work = Work::default();
            assert_eq!(arrive(&mut work, 1, sends_form, way), is_kept, "{way:?}");
        }
    }

    #[test]
    fn a_site_where_the_user_wrote_keeps_its_next_pages() {
        let mut work = Work::default();
        assert!(!arrive(&mut work, 1, false, &["https://example.com/login"]));
        work.note("https://example.com/login", true, false);
        // The look at the page itself knows whether the text was erased.
        assert!(!work.needs_view(&Url::parse("https://example.com/login").unwrap()));
        let shop = ["https://www.example.com/check"];
        assert!(arrive(&mut work, 2, false, &shop));
        let bank = ["https://bank.example/"];
        assert!(!arrive(&mut work, 3, false, &bank));
        work.lose_view();
        assert!(!arrive(&mut work, 3, false, &bank));
        assert!(arrive(&mut work, 3, false, &shop));
        work.note(shop[0], true, false);
        assert!(arrive(&mut work, 3, false, &bank));
        assert!(arrive(&mut work, 4, false, &["https://example.com/thanks"]));
    }

    #[test]
    fn a_frame_that_was_used_counts_until_the_next_page() {
        let mut work = Work::default();
        let page = "https://example.com/";
        arrive(&mut work, 1, false, &[page]);
        work.note(page, false, true);
        assert!(work.needs_view(&Url::parse(page).unwrap()));
        assert!(!arrive(&mut work, 2, false, &[page]));
    }
}
