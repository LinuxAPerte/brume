//! Links that open another application.

use url::Url;

use super::{App, tab::TabId};
use crate::{engine::OutsideLink, platform::applications};

/// Addresses that the engine opens by itself.
const SHOWN: &[&str] = &[
    "about",
    "blob",
    "chrome-extension",
    "data",
    "file",
    "filesystem",
    "http",
    "https",
    "javascript",
    "view-source",
];

pub struct OutsideRequest {
    /// Not the one of any other question.
    pub id: u32,
    pub address: String,
    pub origin: Option<String>,
    /// Not known when the user has not chosen between several applications.
    pub application: Option<String>,
}

pub fn is_outside(url: &Url) -> bool {
    !SHOWN.contains(&url.scheme())
}

/// Address to show: the application still receives the password.
pub fn without_password(address: &str) -> String {
    match Url::parse(address) {
        Ok(mut url) if url.password().is_some() => {
            let _ = url.set_password(None);
            url.into()
        }
        _ => address.to_owned(),
    }
}

impl App {
    /// Asks before opening the application, always: the address comes from the page.
    pub(super) fn ask_to_open(&mut self, id: TabId, link: OutsideLink) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        // Without a click, a page may ask once.
        if tab.outside.is_some() || (!link.by_user && tab.asked_outside) {
            return;
        }
        if self.options.is_demo || !applications::exists_for(&link.address) {
            if link.by_user {
                self.toast("no-application");
            }
            return;
        }
        self.questions.next_id += 1;
        tab.asked_outside = true;
        tab.outside = Some(OutsideRequest {
            id: self.questions.next_id,
            application: applications::name_for(&link.address),
            origin: super::questions::origin_of(&link.from),
            address: link.address,
        });
    }

    pub(super) fn ask_from_page(&mut self, id: TabId, address: String, by_user: bool) {
        let from = self.tabs.get(id).map(|tab| tab.url.clone());
        let from = from.unwrap_or_default();
        self.ask_to_open(
            id,
            OutsideLink {
                address,
                from,
                by_user,
            },
        );
    }

    /// The second click of a hand that goes fast is for the question before this one.
    pub(super) fn answer_outside(&mut self, id: u32, accept: bool) {
        let is_this = |request: &mut OutsideRequest| request.id == id;
        let tab = self.tabs.active_mut();
        let Some(request) = tab.and_then(|tab| tab.outside.take_if(is_this)) else {
            return;
        };
        if accept && !applications::open(&request.address) {
            self.toast("no-application");
        }
        self.focus_view();
    }
}
