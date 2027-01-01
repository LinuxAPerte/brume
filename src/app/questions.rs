//! Questions for the user: permissions of the sites, and what would interrupt the downloads.

use std::collections::{BTreeMap, BTreeSet};

use url::Url;

use super::{App, preferences::Change, sign_in::SignIns, tab::TabId};
use crate::engine::requests::{Permission, PermissionRequest};

/// A question that the user closed this many times is refused until the browser is closed.
const MAX_CLOSED: u8 = 3;

pub struct Question {
    pub id: u32,
    pub tab: TabId,
    pub origin: String,
    pub request: PermissionRequest,
}

/// The pages that are asked for the text of the user before the browser leaves.
#[derive(Default)]
pub struct Texts {
    /// The ones that did not answer yet.
    pub waiting: BTreeSet<i64>,
    /// Whether the others still hold one.
    pub answers: BTreeMap<i64, bool>,
    /// More time was given once.
    pub is_late: bool,
    pub found: usize,
}

#[derive(Default)]
pub struct Questions {
    waiting: Vec<Question>,
    pub(super) next_id: u32,
    /// Answers valid until the browser is closed.
    session: BTreeMap<(String, Permission), bool>,
    /// How many times the user closed a question of a site without an answer.
    closed: BTreeMap<(String, Permission), u8>,
    /// The user wants to leave while files are being downloaded, or with a text that was not sent.
    pub leaving: bool,
    /// It may be an extension that wants to leave.
    pub is_exit_unasked: bool,
    pub(super) texts: Texts,
    pub sign_ins: SignIns,
    /// The user wants to change a setting that restarts the engine meanwhile.
    pub(super) change: Option<Change>,
}

impl Questions {
    /// Oldest question of a tab.
    pub fn for_tab(&self, tab: TabId) -> Option<&Question> {
        self.waiting.iter().find(|question| question.tab == tab)
    }

    /// Refuses the questions of a page that is gone.
    pub fn leave_page(&mut self, tab: TabId) {
        self.waiting.retain(|question| question.tab != tab);
        self.sign_ins.cancel(tab);
    }

    pub fn forget_tab(&mut self, tab: TabId) {
        self.leave_page(tab);
        self.sign_ins.forget(tab);
    }

    pub fn forget_all(&mut self) {
        self.waiting.clear();
        self.sign_ins.forget_all();
        self.leaving = false;
        self.texts = Texts::default();
        self.change = None;
    }
}

impl App {
    pub(super) fn ask_permission(&mut self, tab: TabId, request: PermissionRequest) {
        let Some(origin) = origin_of(&request.address) else {
            return;
        };
        // Windows finds the position by asking Microsoft, without the proxy.
        if self.settings.mullvad && request.permission == Permission::Location {
            return request.answer(false);
        }
        if let Some(&allow) = self.permissions_of(&origin).get(&request.permission) {
            self.prepare_answer(tab, request.permission, allow);
            return request.answer(allow);
        }
        self.questions.next_id += 1;
        let id = self.questions.next_id;
        self.questions.waiting.push(Question {
            id,
            tab,
            origin,
            request,
        });
    }

    /// A bubble is cut before it receives what it asked for: a file goes the other way. A page that uses the camera or the
    /// microphone is not stopped when it is hidden.
    fn prepare_answer(&mut self, tab: TabId, permission: Permission, allow: bool) {
        if allow && permission != Permission::Downloads {
            self.cut_before_giving(tab);
        }
        if let Some(tab) = self.tabs.get_mut(tab) {
            tab.is_capturing |=
                allow && matches!(permission, Permission::Camera | Permission::Microphone);
        }
    }

    /// Answers given for a site, remembered or valid for this session.
    pub(super) fn permissions_of(&self, origin: &str) -> BTreeMap<Permission, bool> {
        let session = self.questions.session.iter();
        let mut answers: BTreeMap<_, _> = session
            .filter(|((site, _), _)| site == origin)
            .map(|((_, permission), &allow)| (*permission, allow))
            .collect();
        answers.extend(self.settings.permissions.get(origin).into_iter().flatten());
        answers
    }

    pub(super) fn answer_permission(&mut self, id: u32, allow: bool, remember: bool) {
        let Some(index) = self
            .questions
            .waiting
            .iter()
            .position(|question| question.id == id)
        else {
            return;
        };
        let question = self.questions.waiting.remove(index);
        let permission = question.request.permission;
        self.prepare_answer(question.tab, permission, allow);
        question.request.answer(allow);
        // The same page often asks twice for the same thing.
        let origin = question.origin;
        let same =
            |other: &Question| other.origin == origin && other.request.permission == permission;
        while let Some(index) = self.questions.waiting.iter().position(same) {
            let other = self.questions.waiting.remove(index);
            self.prepare_answer(other.tab, permission, allow);
            other.request.answer(allow);
        }
        if remember {
            self.settings
                .permissions
                .entry(origin)
                .or_default()
                .insert(permission, allow);
            self.save_settings();
        } else {
            self.questions.session.insert((origin, permission), allow);
        }
    }

    /// The user gives no answer. A page that asked many times for the same thing is not closed as many times.
    pub(super) fn dismiss_permission(&mut self, id: u32) {
        let waiting = &mut self.questions.waiting;
        let Some(closed) = waiting.iter().position(|question| question.id == id) else {
            return;
        };
        let closed = waiting.remove(closed);
        waiting.retain(|other| {
            (other.tab, &other.origin, other.request.permission)
                != (closed.tab, &closed.origin, closed.request.permission)
        });
        // A page that asks again and again has its answer.
        let subject = (closed.origin, closed.request.permission);
        let times = self.questions.closed.entry(subject.clone()).or_default();
        *times += 1;
        if *times == MAX_CLOSED {
            self.questions.session.insert(subject, false);
        }
    }

    /// Nothing is left to interrupt: a setting that was waiting for an answer is applied. Brume does
    /// not leave by itself.
    pub(super) fn end_download_questions(&mut self) {
        if self.downloads.running() > 0 {
            return;
        }
        let texts = &self.questions.texts;
        if texts.waiting.is_empty() && texts.found == 0 {
            self.stay();
        }
        if let Some(change) = self.questions.change.take() {
            self.apply_setting(change);
        }
    }

    /// Changes or removes a remembered answer.
    pub(super) fn set_permission(
        &mut self,
        origin: &str,
        permission: Permission,
        allow: Option<bool>,
    ) {
        let subject = (origin.to_owned(), permission);
        self.questions.session.remove(&subject);
        self.questions.closed.remove(&subject);
        let answers = self
            .settings
            .permissions
            .entry(origin.to_owned())
            .or_default();
        match allow {
            Some(allow) => answers.insert(permission, allow),
            None => answers.remove(&permission),
        };
        self.settings
            .permissions
            .retain(|_, answers| !answers.is_empty());
        self.save_settings();
    }
}

pub fn origin_of(address: &str) -> Option<String> {
    let origin = Url::parse(address).ok()?.origin();
    origin.is_tuple().then(|| origin.ascii_serialization())
}
