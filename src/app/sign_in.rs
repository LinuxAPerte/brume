//! Passwords asked by the sites themselves, with the HTTP answer 401.

use std::collections::HashMap;

use serde_json::{Value, json};
use url::Url;

use super::{App, opening::Target, policy::is_same_page, questions::origin_of, tab::TabId};
use crate::{
    engine::{
        LoadError,
        sign_in::{Credentials, SignInRequest},
        view::View,
    },
    privacy::https::is_local,
};

struct Question {
    id: u32,
    origin: String,
    /// Someone else can read the password on its way.
    is_exposed: bool,
    /// The last answer was wrong.
    refused: bool,
    /// They all get the same answer.
    requests: Vec<SignInRequest>,
}

/// What a tab remembers until the user opens another page.
#[derive(Default)]
struct SignIn {
    question: Option<Question>,
    /// Addresses that already received an answer. If one asks again, the answer was wrong.
    answered: Vec<String>,
    /// Address whose question was closed. A page that loads itself again must not trap the user, so
    /// nothing more is asked.
    declined: Option<String>,
    /// Asked for a page that the user is leaving. An answer, even a refusal, would open it again.
    late: Vec<SignInRequest>,
}

#[derive(Default)]
pub struct SignIns {
    tabs: HashMap<TabId, SignIn>,
    last_id: u32,
}

impl SignIns {
    pub fn is_asking(&self, tab: TabId) -> bool {
        self.question(tab).is_some()
    }

    fn question(&self, tab: TabId) -> Option<&Question> {
        self.tabs.get(&tab)?.question.as_ref()
    }

    /// Cancels the question of a tab whose page is gone.
    pub fn cancel(&mut self, tab: TabId) {
        if let Some(sign_in) = self.tabs.get_mut(&tab) {
            sign_in.question = None;
            sign_in.late.clear();
        }
    }

    /// Lets a tab ask again.
    pub fn forget(&mut self, tab: TabId) {
        self.tabs.remove(&tab);
    }

    pub fn forget_all(&mut self) {
        self.tabs.clear();
    }

    /// Why the engine shows nothing, when it does not know it.
    pub fn error_at(&self, tab: TabId, address: &str) -> LoadError {
        let declined = self
            .tabs
            .get(&tab)
            .and_then(|sign_in| sign_in.declined.as_deref());
        if declined.is_some_and(|declined| is_same_page(declined, address)) {
            LoadError::SignIn
        } else {
            LoadError::Other
        }
    }
}

impl App {
    pub(super) fn ask_to_sign_in(&mut self, id: TabId, request: SignInRequest) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        // What the user writes here is made to be sent, which a bubble never does.
        if tab.bubble.is_some() {
            return;
        }
        // Not `tab.url`: it can still be the one of the page before.
        let pages = tab.view.as_ref().map(View::asking_pages);
        let is_left = self.policy.is_left(id, &request.address);
        // The page that the user is leaving never asks in the place of the next one.
        let pages = pages.iter().flatten().take(if is_left { 2 } else { 1 });
        let mut origins = pages.filter_map(|page| asking_origin(&request.address, page));
        let Some(origin) = origins.next() else {
            return;
        };
        let sign_ins = &mut self.questions.sign_ins;
        let sign_in = sign_ins.tabs.entry(id).or_default();
        if is_left {
            return sign_in.late.push(request);
        }
        if sign_in.declined.is_some() {
            return;
        }
        let given = tab
            .target
            .as_mut()
            .filter(|target| origin_of(&target.url).as_ref() == Some(&origin))
            .and_then(|target| target.credentials.take());
        if let Some(credentials) = given {
            tab.upgrade_answered();
            sign_in.answered.push(request.address.clone());
            return request.answer(&credentials);
        }
        // The engine already tried the password of a link.
        let is_link_refused = tab.target.as_ref().is_some_and(|target| {
            origin_of(&target.url).as_ref() == Some(&origin)
                && Url::parse(&target.url).is_ok_and(|url| url.password().is_some())
        });
        let refused = is_link_refused || sign_in.answered.contains(&request.address);
        match &mut sign_in.question {
            Some(question) if question.origin == origin => {
                question.refused |= refused;
                question.requests.push(request);
            }
            question => {
                sign_ins.last_id += 1;
                *question = Some(Question {
                    id: sign_ins.last_id,
                    is_exposed: Url::parse(&origin)
                        .is_ok_and(|url| url.scheme() != "https" && !is_local(&url)),
                    origin,
                    refused,
                    requests: vec![request],
                });
            }
        }
        // The user may need more time than a server that does not answer.
        tab.upgrade_answered();
    }

    /// The page that the user was leaving stays: it can ask for its passwords.
    pub(super) fn ask_late_sign_ins(&mut self, id: TabId) {
        if let Some(sign_in) = self.questions.sign_ins.tabs.get_mut(&id) {
            for request in std::mem::take(&mut sign_in.late) {
                self.ask_to_sign_in(id, request);
            }
        }
    }

    /// Answers the question with this number, or cancels it without credentials.
    pub(super) fn answer_sign_in(&mut self, id: u32, credentials: Option<Credentials>) {
        let mut tabs = self.questions.sign_ins.tabs.iter_mut();
        let Some((tab, sign_in, question)) = tabs.find_map(|(tab, sign_in)| {
            let question = sign_in.question.take_if(|question| question.id == id)?;
            Some((*tab, sign_in, question))
        }) else {
            return;
        };
        let Some(credentials) = credentials else {
            let last = question.requests.last();
            sign_in.declined = last.map(|request| request.address.clone());
            return self.focus_view();
        };
        let target = self.tabs.get(tab).and_then(|tab| tab.target.as_ref());
        if let Some(target) = target.and_then(without_identity) {
            // The engine would go on with the name and the password of the link.
            drop(question);
            self.load(
                tab,
                Target {
                    credentials: Some(credentials),
                    ..target
                },
            );
        } else {
            for request in question.requests {
                sign_in.answered.push(request.address.clone());
                request.answer(&credentials);
            }
        }
        self.focus_view();
    }

    /// Tells whether a navigation that ended goes on: after the answer of the user, the engine opens
    /// the page again, or the one that the site shows without a password.
    pub(super) fn waits_for_sign_in(&mut self, id: TabId, error: Option<LoadError>) -> bool {
        if let Some(LoadError::SignIn | LoadError::ProxySignIn) = error
            && let Some(tab) = self.tabs.get_mut(id)
        {
            // This says nothing about the encryption of the site.
            tab.upgrade_answered();
        }
        if error == Some(LoadError::ProxySignIn) {
            // The page has the address of the proxy: the question looked like one of the page.
            self.questions.sign_ins.cancel(id);
        }
        error == Some(LoadError::SignIn)
    }

    pub(super) fn sign_in_state(&self, tab: TabId) -> Option<Value> {
        let question = self.questions.sign_ins.question(tab)?;
        Some(json!({
            "kind": "sign-in",
            "id": question.id,
            "origin": question.origin,
            "isExposed": question.is_exposed,
            "refused": question.refused,
        }))
    }
}

/// The same page, when its address holds a name or a password.
fn without_identity(target: &Target) -> Option<Target> {
    let mut url = Url::parse(&target.url).ok()?;
    if url.username().is_empty() && url.password().is_none() {
        return None;
    }
    Credentials::take_from(&mut url);
    Some(Target {
        url: url.into(),
        asked: target.asked.clone(),
        upgraded_from: None,
        is_foreign: target.is_foreign,
        credentials: None,
    })
}

/// Origin of a request that comes from the page itself. A frame of another site could imitate the
/// page to receive its password, and a proxy, which gives its own address, is not a site.
fn asking_origin(request: &str, page: &str) -> Option<String> {
    origin_of(request).filter(|origin| origin_of(page).as_ref() == Some(origin))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_page_itself_may_ask() {
        let page = "http://nas.test:5000/files?a=1#top";
        let asking = |request| asking_origin(request, page);
        assert_eq!(
            asking("http://nas.test:5000/image").as_deref(),
            Some("http://nas.test:5000")
        );
        for other in [
            "http://nas.test/image",
            "https://nas.test:5000/image",
            "http://photos.nas.test:5000/image",
            "http://other.test:5000/image",
            // What the engine gives for a proxy.
            "http://nas.test:8080/",
        ] {
            assert_eq!(asking(other), None, "{other}");
        }
        assert_eq!(asking_origin("about:blank", "about:blank"), None);
    }
}
