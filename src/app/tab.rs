//! One tab: its page, what it is opening, and what it must tell the user.

use std::{cell::Cell, rc::Rc, time::Instant};

use url::Url;

use super::{
    bubble::Bubble,
    early::Early,
    opening::{Pending, Problem, Target},
    outside::OutsideRequest,
    preview::Preview,
    questions::origin_of,
    reading::Reader,
    sealing::Sealing,
    sleep::Sleep,
    tabs::GroupId,
    visits::Around,
    work::Work,
};
use crate::{
    clock,
    engine::{
        Navigation,
        dialogs::ScriptDialog,
        view::{View, Visits},
    },
};

pub type TabId = u32;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    NewTab,
    Settings,
    Page,
}

pub struct Tab {
    pub id: TabId,
    pub kind: Kind,
    /// When it was opened, in milliseconds since 1970.
    pub opened: u64,
    pub group: Option<GroupId>,
    /// The bookmark of the pinned site that this tab shows.
    pub pin: Option<u32>,
    /// Its title changed since the user last saw it, such as a new letter.
    pub has_news: bool,
    pub view: Option<View>,
    /// View made before its page can be opened, see `early`.
    pub early: Early,
    /// Number under which the view speaks.
    pub owner: Option<Rc<Cell<TabId>>>,
    /// Set when the tab is apart from the others.
    pub bubble: Option<Bubble>,
    pub pending: Option<Pending>,
    /// Address of the page, or the one that the problem is about.
    pub url: String,
    pub target: Option<Target>,
    pub title: String,
    /// Changes with the icon, so that the interface asks for the new one. `None` without icon.
    pub icon: Option<u32>,
    pub loading: bool,
    /// The engine replaced the page by a message, which the interface covers with its own.
    pub failed: bool,
    /// The current navigation met a certificate that cannot be trusted.
    pub certificate_refused: bool,
    /// Current navigation of the engine. The end of an older one is ignored.
    pub navigation: u64,
    /// Address that Brume asked for just before the current one. The engine can still announce it.
    overtaken: Option<String>,
    /// The engine has a page to show.
    pub painted: bool,
    /// That page was behind a message. It is not worth showing again while the next one loads.
    pub covered: bool,
    /// The engine put its message in the place of the page on screen, which is now one step behind in the history.
    /// Only for the encrypted version of an address, which the user did not ask for.
    pub is_page_behind: bool,
    pub problem: Option<Problem>,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub around: Around,
    pub playing: bool,
    pub muted: bool,
    pub zoom: f64,
    /// Requests stopped on this page, by host.
    pub blocked: Vec<(String, u32)>,
    pub blocked_total: u32,
    pub reader: Reader,
    /// Tab to go back to when this one is closed.
    pub opener: Option<TabId>,
    /// When the user last looked at it, or when it last did something for them. Until then, when it was opened.
    pub last_needed: Instant,
    /// The user has seen this tab, at least once.
    pub was_chosen: bool,
    /// Rank of the view among all those created, see `link_tabs`.
    pub view_order: u32,
    /// Identifier of the tab in the internal extension.
    pub extension_id: Option<i64>,
    pub blocked_window: Option<String>,
    /// The page can use the script of the one that opened it. Assumed until the extension has looked.
    pub has_opener: bool,
    pub work: Work,
    /// The page was allowed to use the camera, the microphone or the screen: it can be a call.
    pub is_capturing: bool,
    pub sleep: Sleep,
    pub preview: Preview,
    /// The page shows a drawing or a film, which it could not draw again. `None` when it is not known.
    pub draws: Option<bool>,
    /// Its lists are drawn in the page, where the veil hides them too.
    pub lists_in_page: bool,
    /// The page was asked whether the tab can be closed.
    pub is_closing: bool,
    /// Where the tab goes instead of closing, once the page answered: the visits, and how far.
    pub way: Option<(Visits, isize)>,
    pub dialog: Option<ScriptDialog>,
    /// Dialogs opened by this page.
    pub dialog_count: u32,
    /// The user does not want other dialogs of this page.
    pub is_silenced: bool,
    /// Page stopped by the lists. The blocker may say it before the navigation is announced.
    pub stopped: Option<(String, Instant)>,
    /// Page chosen by the user that ended before it arrived, while nothing was on screen.
    pub missed: Option<(String, Instant)>,
    pub outside: Option<OutsideRequest>,
    /// The page already asked to open an application by itself.
    pub asked_outside: bool,
    pub sealing: Sealing,
}

impl Tab {
    pub fn new(id: TabId, kind: Kind) -> Self {
        Self {
            id,
            kind,
            opened: clock::milliseconds(),
            group: None,
            pin: None,
            has_news: false,
            view: None,
            early: Early::default(),
            owner: None,
            bubble: None,
            pending: None,
            url: String::new(),
            target: None,
            title: String::new(),
            icon: None,
            loading: false,
            failed: false,
            certificate_refused: false,
            navigation: 0,
            overtaken: None,
            painted: false,
            covered: false,
            is_page_behind: false,
            problem: None,
            can_go_back: false,
            can_go_forward: false,
            around: Around::default(),
            playing: false,
            muted: false,
            zoom: 1.0,
            blocked: Vec::new(),
            blocked_total: 0,
            reader: Reader::default(),
            opener: None,
            last_needed: Instant::now(),
            was_chosen: false,
            view_order: 0,
            extension_id: None,
            blocked_window: None,
            has_opener: false,
            work: Work::default(),
            is_capturing: false,
            sleep: Sleep::default(),
            preview: Preview::default(),
            draws: None,
            lists_in_page: false,
            is_closing: false,
            way: None,
            dialog: None,
            dialog_count: 0,
            is_silenced: false,
            stopped: None,
            missed: None,
            outside: None,
            asked_outside: false,
            sealing: Sealing::default(),
        }
    }

    /// The view that the engine has for this tab, even if it is still empty.
    pub fn any_view(&self) -> Option<&View> {
        self.view.as_ref().or(self.early.view())
    }

    /// Tells whether the view must be on screen, instead of a screen of the interface.
    pub fn shows_page(&self) -> bool {
        self.kind == Kind::Page
            && self.has_content()
            && self.problem.is_none()
            && !self.reader.is_shown()
    }

    /// Tells whether there is something to show until the next page arrives.
    pub fn has_content(&self) -> bool {
        self.painted && !self.covered
    }

    /// Version of the picture that stands for the page being opened again.
    pub fn picture(&self) -> Option<u32> {
        let picture = self.sleep.picture.as_ref();
        picture
            .filter(|picture| picture.url == self.shown_url())
            .map(|picture| picture.version)
    }

    /// What the tab looks like in the views of several tabs.
    pub fn look(&self) -> Option<u32> {
        self.picture().or_else(|| self.preview.of(self.shown_url()))
    }

    /// Address to show: always the one of the page on screen, unless the user asked for another.
    pub fn shown_url(&self) -> &str {
        match &self.target {
            Some(target) if !self.has_content() => &target.url,
            Some(target) => target.asked.as_ref().unwrap_or(&self.url),
            None => &self.url,
        }
    }

    /// Tells whether a navigation of the engine is the one that Brume asked for, or what follows.
    pub fn is_expected(&self, navigation: &Navigation) -> bool {
        if navigation.redirected {
            navigation.id == self.navigation
        } else {
            self.navigation == 0 && navigation.by_user
        }
    }

    /// Brume is going to open this address. Returns whether it was already opening another one.
    pub fn aim(&mut self, target: Target) -> bool {
        // What the engine still says about the previous address no longer counts.
        self.navigation = 0;
        self.overtaken = self.target.replace(target).map(|previous| previous.url);
        self.overtaken.is_some()
    }

    /// Tells whether a navigation comes from the page that Brume is about to replace, or from the
    /// address that it asked for before.
    pub fn is_late(&self, navigation: &Navigation) -> bool {
        let other = |target: &Target| target.url != navigation.url;
        let is_older = !navigation.by_user
            || navigation.redirected
            || self.overtaken.as_ref() == Some(&navigation.url);
        self.navigation == 0 && is_older && self.target.as_ref().is_some_and(other)
    }

    /// A navigation starts in the view. Returns whether the user is behind it.
    pub fn start(&mut self, navigation: &Navigation) -> bool {
        let expected = self.target.take().filter(|target| {
            // The engine opens the same address again after a password.
            self.is_expected(navigation) || target.url == navigation.url
        });
        // Brume opens the encrypted version of an address, even when a page asked for it.
        let is_upgrade = expected
            .as_ref()
            .is_some_and(|target| target.upgraded_from.is_some());
        let by_user = navigation.by_user && !navigation.redirected && !is_upgrade;
        if by_user {
            // The address that waited for the blocker is not wanted any more.
            self.pending = None;
        }
        let next = Target {
            url: navigation.url.clone(),
            asked: None,
            upgraded_from: None,
            is_foreign: false,
            credentials: None,
        };
        self.target = Some(match expected {
            Some(target) => Target {
                asked: target.asked,
                credentials: target
                    .credentials
                    .filter(|_| origin_of(&target.url) == origin_of(&next.url)),
                upgraded_from: target.upgraded_from,
                is_foreign: target.is_foreign,
                ..next
            },
            None => next,
        });
        // The user goes back from the first screen, which took the place of a file.
        self.kind = Kind::Page;
        self.loading = true;
        self.failed = false;
        self.certificate_refused = false;
        self.navigation = navigation.id;
        self.leave_problem();
        self.blocked_window = None;
        self.dialog = None;
        self.outside = None;
        if by_user {
            self.may_ask_again();
        }
        by_user
    }

    /// Closes the view that has not opened anything.
    pub fn lose_early_view(&mut self) {
        self.early.forget();
        self.extension_id = None;
    }

    /// Closes the view, and forgets what the engine said about its page.
    pub fn lose_view(&mut self) {
        self.sealing.restart();
        self.view = None;
        self.early.forget();
        self.extension_id = None;
        self.painted = false;
        self.covered = false;
        self.is_page_behind = false;
        self.forget_engine_history();
        self.playing = false;
        self.is_capturing = false;
        self.is_closing = false;
        self.way = None;
        self.dialog = None;
        self.work.lose_view();
    }

    /// The engine shows a message of its own, which counts as a page in its history.
    pub fn show_engine_message(&mut self) {
        // The same address would take the place of the page there too.
        let is_elsewhere =
            |target: &Target| target.upgraded_from.is_some() && target.url != self.url;
        // Nobody asks the user before a payment leaves a second time.
        let can_come_back = self.painted && !self.work.is_answer();
        let is_page_behind = can_come_back && self.target.as_ref().is_some_and(is_elsewhere);
        self.replace_page();
        self.painted = false;
        self.is_page_behind = is_page_behind;
    }

    /// A file came instead of a page. Returns whether the page that the user was reading is one step behind.
    pub fn return_from_file(&mut self) -> bool {
        self.loading = false;
        if self.painted {
            return false;
        }
        // Closed with its address, it would come back with the last closed tab.
        self.url.clear();
        self.title.clear();
        self.target = None;
        // Once only: the user can refuse what the page needs to come back.
        if !std::mem::take(&mut self.is_page_behind) || !self.around.engine_can_go(true) {
            return false;
        }
        // What the engine still says about the file no longer counts.
        self.navigation = 0;
        self.missed = None;
        self.loading = true;
        true
    }

    /// Something else took the place of the page that was in the view.
    pub fn replace_page(&mut self) {
        self.is_capturing = false;
        self.sealing.leave();
        self.covered = false;
        self.is_page_behind = false;
        self.blocked.clear();
        self.blocked_total = 0;
        self.reader.leave();
    }

    /// Only the certificate of the page being opened stops it, not the one of an image.
    pub fn refuse_certificate(&mut self, address: &str) {
        let host = |address: &str| Some(Url::parse(address).ok()?.origin());
        self.certificate_refused |= self
            .target
            .as_ref()
            .is_some_and(|target| host(&target.url) == host(address));
    }

    /// The user opened something. A page that loads itself again does not get this right.
    pub fn may_ask_again(&mut self) {
        self.dialog_count = 0;
        self.is_silenced = false;
        self.asked_outside = false;
    }

    /// The server answered: its encryption is not in doubt.
    pub fn upgrade_answered(&mut self) {
        if let Some(target) = &mut self.target {
            target.upgraded_from = None;
        }
    }

    /// Keeps the address of the user when the navigation ends without any page.
    pub fn miss(&mut self) {
        self.missed = self
            .target
            .as_ref()
            .filter(|target| target.asked.is_some() && !self.has_content())
            .map(|target| (target.url.clone(), Instant::now()));
    }

    /// Tells whether this address is the one that Brume asked for, without any news of the engine.
    pub fn is_waiting_for(&self, url: &str) -> bool {
        self.navigation == 0 && self.target.as_ref().is_some_and(|target| target.url == url)
    }

    /// The engine gives the address of a new page just before the page, or before the message that it shows instead.
    /// Until then, the address is still the one of the page on screen.
    pub fn address_changed(&mut self, url: String) {
        let is_blank = self.loading && url == "about:blank";
        let is_coming =
            self.navigation != 0 && (self.target.as_ref()).is_some_and(|target| target.url == url);
        if self.problem.is_none() && !is_blank && !is_coming {
            self.follow(url);
        }
    }

    /// The navigation ended without a new page: the one before it comes back. The address stays when
    /// there is nothing else to show.
    pub fn give_up(&mut self) {
        let target = self.target.take();
        if self.problem.is_some() {
            return;
        }
        self.covered = false;
        if !self.painted {
            if let Some(target) = target {
                self.url = target.url;
            }
        } else if let Some(url) = self.view.as_ref().and_then(View::url) {
            self.follow(url);
        }
    }

    pub fn leave_problem(&mut self) {
        if let Some(problem) = self.problem.take() {
            self.covered = problem != Problem::Crashed;
        }
    }

    /// Title to show: the engine still has the one of the previous page when a page did not open.
    pub fn shown_title(&self) -> &str {
        match self.problem {
            None | Some(Problem::Crashed) if !self.covered => self.title.trim(),
            _ => "",
        }
    }

    pub fn count_blocked(&mut self, host: String) {
        self.blocked_total += 1;
        match self.blocked.iter_mut().find(|(known, _)| *known == host) {
            Some((_, count)) => *count += 1,
            None => self.blocked.push((host, 1)),
        }
    }
}

#[cfg(test)]
mod tests;
