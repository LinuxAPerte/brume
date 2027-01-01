//! Decisions that the engine needs at once, in the middle of a navigation.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

use url::Url;

use super::{
    App,
    bubble::Wire,
    outside::is_outside,
    queue::{Event, Queue, Stop},
    shortcuts,
    tab::TabId,
};
use crate::{
    engine::{Key, KeyPress, LoadError, Navigation, ViewClient, ViewEvent},
    privacy::{
        https::{HttpsRules, Verdict},
        phishing::Phishing,
    },
};

/// A page that sends its visitor back to HTTP by script starts a new navigation each time. Coming
/// back to the same address that fast is treated as a loop.
const LOOP_DELAY: Duration = Duration::from_secs(10);
/// Addresses replaced in this time before a loop that never uses the same one twice is stopped. The
/// engine has the same limit for its redirections, but each replacement is new for it.
const MAX_UPGRADES: usize = 20;

/// Page asked for in the interface, until it arrives.
struct Chosen {
    url: String,
    /// Zero until the engine starts to open it.
    navigation: u64,
}

pub struct Policy {
    pub https: RefCell<HttpsRules>,
    pub phishing: RefCell<Phishing>,
    /// Unencrypted addresses replaced one after the other.
    upgraded: RefCell<HashMap<TabId, Vec<(Url, Instant)>>>,
    chosen: RefCell<HashMap<TabId, Chosen>>,
    /// Fake pages that were open before the list named them, and whether they had loaded. Their scripts still run under the
    /// warning.
    warned: RefCell<HashMap<TabId, bool>>,
    /// Address of the hidden page of the blocker, once its extension is loaded.
    pub control: RefCell<Option<String>>,
    queue: Rc<Queue>,
}

impl Policy {
    pub fn new(https: HttpsRules, queue: Rc<Queue>) -> Rc<Self> {
        Rc::new(Self {
            https: RefCell::new(https),
            phishing: RefCell::default(),
            upgraded: RefCell::default(),
            chosen: RefCell::default(),
            warned: RefCell::default(),
            control: RefCell::default(),
            queue,
        })
    }

    /// The user opened something in this tab: what happened before no longer counts.
    pub fn forget(&self, tab: TabId) {
        self.upgraded.borrow_mut().remove(&tab);
        self.chosen.borrow_mut().remove(&tab);
        self.release(tab);
    }

    /// The page in this tab cannot leave its warning by itself.
    pub fn hold(&self, tab: TabId, has_loaded: bool) {
        self.warned.borrow_mut().insert(tab, has_loaded);
    }

    /// The user leaves the warning. Tells whether a page that had loaded is under it.
    pub fn release(&self, tab: TabId) -> bool {
        self.warned.borrow_mut().remove(&tab).unwrap_or_default()
    }

    /// The page in this tab must leave its place to the next one, which the user asked for.
    pub fn choose(&self, tab: TabId, url: &str) {
        let chosen = Chosen {
            url: url.to_owned(),
            navigation: 0,
        };
        self.chosen.borrow_mut().insert(tab, chosen);
    }

    /// What the user asked for is not coming any more.
    pub fn give_up(&self, tab: TabId) {
        self.chosen.borrow_mut().remove(&tab);
    }

    /// Tells whether the page that the user asked for has not arrived yet.
    #[cfg(target_os = "linux")]
    fn is_leaving(&self, tab: TabId) -> bool {
        self.chosen.borrow().contains_key(&tab)
    }

    /// Tells whether the user opened something else since this navigation was stopped.
    pub fn is_overtaken(&self, tab: TabId, navigation: u64) -> bool {
        let chosen = self.chosen.borrow();
        chosen
            .get(&tab)
            .is_some_and(|chosen| chosen.navigation != navigation)
    }

    /// Tells whether an address belongs to the page that the user is leaving.
    pub fn is_left(&self, tab: TabId, address: &str) -> bool {
        let chosen = self.chosen.borrow();
        chosen
            .get(&tab)
            .is_some_and(|chosen| chosen.navigation != 0 && !is_same_page(&chosen.url, address))
    }

    /// Follows the page chosen by the user. Returns false for a navigation started by the scripts of
    /// the page that it replaces: the engine can accept it until the very last moment.
    fn follow(&self, tab: TabId, navigation: &Navigation) -> bool {
        let mut tabs = self.chosen.borrow_mut();
        let Some(chosen) = tabs.get_mut(&tab) else {
            return true;
        };
        let is_redirected = navigation.redirected && navigation.id == chosen.navigation;
        // The engine can write the same address in another way.
        let is_start = chosen.navigation == 0
            && navigation.by_user
            && !navigation.redirected
            && is_same_host(&chosen.url, &navigation.url);
        // It opens the same address again after a password.
        if is_redirected || is_start || navigation.url == chosen.url {
            chosen.url.clone_from(&navigation.url);
            chosen.navigation = navigation.id;
            return true;
        }
        // The page on screen stays until the engine starts to open the other one.
        if chosen.navigation == 0 || navigation.redirected {
            return true;
        }
        if navigation.by_user {
            tabs.remove(&tab);
        }
        navigation.by_user
    }

    fn arrived(&self, tab: TabId, navigation: u64) {
        let mut tabs = self.chosen.borrow_mut();
        if tabs
            .get(&tab)
            .is_some_and(|chosen| chosen.navigation == navigation)
        {
            tabs.remove(&tab);
        }
    }

    fn check(&self, tab: TabId, navigation: &Navigation) -> bool {
        if !self.follow(tab, navigation) {
            return false;
        }
        let Ok(url) = Url::parse(&navigation.url) else {
            return true;
        };
        if is_outside(&url) {
            self.queue
                .push(Event::Stopped(tab, navigation.clone(), Stop::Outside));
            return false;
        }
        if self.phishing.borrow().stops(&url) {
            self.queue
                .push(Event::Stopped(tab, navigation.clone(), Stop::Phishing));
            return false;
        }
        if self.warned.borrow().contains_key(&tab) {
            return false;
        }
        let mut tabs = self.upgraded.borrow_mut();
        let upgraded = tabs.entry(tab).or_default();
        let is_recent = |time: &Instant| time.elapsed() < LOOP_DELAY;
        let is_loop = upgraded
            .iter()
            .any(|(known, time)| *known == url && (navigation.redirected || is_recent(time)))
            || upgraded.iter().filter(|(_, time)| is_recent(time)).count() >= MAX_UPGRADES;
        let stop = match self.https.borrow().check(&url, is_loop) {
            Verdict::Allow => return true,
            Verdict::Upgrade(secure) => {
                upgraded.retain(|(_, time)| is_recent(time));
                upgraded.push((url, Instant::now()));
                Stop::Upgrade(secure)
            }
            Verdict::Unavailable => Stop::Unavailable,
        };
        self.queue
            .push(Event::Stopped(tab, navigation.clone(), stop));
        false
    }
}

fn is_same_host(one: &str, other: &str) -> bool {
    let (Ok(one), Ok(other)) = (Url::parse(one), Url::parse(other)) else {
        return false;
    };
    (one.scheme(), one.host(), one.port()) == (other.scheme(), other.host(), other.port())
}

/// The engine keeps the part after `#` in some addresses only.
pub fn is_same_page(one: &str, other: &str) -> bool {
    one.split('#').next() == other.split('#').next()
}

/// Sends the events of one view to the queue.
pub struct Client {
    pub source: Source,
    pub policy: Rc<Policy>,
    pub queue: Rc<Queue>,
    /// Only for a bubble.
    pub wire: Option<Rc<Wire>>,
}

pub enum Source {
    /// The view can go to another tab, or be parked under a number of its own.
    Page(Rc<Cell<TabId>>),
    Interface,
    Blocker,
    /// The small window of the extension that has this identifier.
    Extension(String),
}

impl ViewClient for Client {
    fn event(&self, event: ViewEvent) {
        // They would carry something out of the bubble. An unanswered request is refused.
        if let (Some(_), ViewEvent::NewWindow(_) | ViewEvent::OutsideLink(_)) = (&self.wire, &event)
        {
            // Otherwise a link that asks for a tab seems broken.
            if matches!(&event, ViewEvent::NewWindow(request) if request.user_initiated) {
                self.queue.then(|app| app.toast("bubble-link"));
            }
            return;
        }
        if let Source::Page(owner) = &self.source {
            let tab = owner.get();
            match event {
                ViewEvent::ContentLoading {
                    id,
                    is_error: false,
                } => self.policy.arrived(tab, id),
                ViewEvent::NavigationCompleted { id, error }
                    if error != Some(LoadError::SignIn) =>
                {
                    self.policy.arrived(tab, id);
                }
                _ => {}
            }
        }
        self.queue.push(match &self.source {
            Source::Page(owner) => Event::Page(owner.get(), event),
            Source::Interface => Event::Interface(event),
            Source::Blocker => Event::Blocker(event),
            Source::Extension(id) => {
                let id = id.clone();
                return self.queue.then(move |app| app.extension_event(&id, event));
            }
        });
    }

    fn allow_navigation(&self, navigation: &Navigation) -> bool {
        // The page keeps what the user wrote in it.
        if self.wire.as_ref().is_some_and(|wire| wire.is_cut()) {
            return false;
        }
        match &self.source {
            Source::Page(owner) => self.policy.check(owner.get(), navigation),
            // The interface only ever shows its own page, whatever a script or a dropped file asks.
            Source::Interface => navigation
                .url
                .starts_with(&format!("{}/", crate::engine::content::ORIGIN)),
            // Its page talks to Brume. Another extension can send its view anywhere, without any permission.
            Source::Blocker => match self.policy.control.borrow().as_deref() {
                Some(control) => navigation.url == control,
                None => navigation.url == "about:blank",
            },
            Source::Extension(id) => {
                let own = format!("chrome-extension://{id}/");
                let is_own = navigation.url.starts_with(&own) || navigation.url == "about:blank";
                if !is_own {
                    let address = navigation.url.clone();
                    self.queue.then(move |app| app.leave_extension(&address));
                }
                is_own
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn receives(&self) {
        if let Some(wire) = &self.wire {
            wire.cut();
        }
    }

    #[cfg(target_os = "linux")]
    fn is_leaving(&self) -> bool {
        matches!(&self.source, Source::Page(owner) if self.policy.is_leaving(owner.get()))
    }

    fn shortcut(&self, key: KeyPress) -> bool {
        if key.key == Key::Escape && matches!(self.source, Source::Extension(_)) {
            self.queue.then(App::close_extension);
            return true;
        }
        if key.key == Key::Escape {
            self.queue.then(App::escape_fullscreen);
        }
        let Some(action) = shortcuts::action(key) else {
            return false;
        };
        if action.leads_to_a_field() {
            crate::timeline::mark("a field is asked for");
            #[cfg(windows)]
            self.queue
                .leave_pages(matches!(self.source, Source::Page(_)));
            self.queue.first(App::leave_page_to_type);
        }
        self.queue.then(move |app| app.run_shortcut(action));
        true
    }

    fn typed(&self, letter: char) -> bool {
        let is_kept = matches!(self.source, Source::Interface);
        if is_kept {
            self.queue.then(move |app| app.keep_letter(letter));
        }
        is_kept
    }

    #[cfg(windows)]
    fn repeated_shortcut(&self, key: KeyPress) -> bool {
        // Asked twice, a tab closes without the question of its page, and the next ones would follow.
        shortcuts::action(key) == Some(shortcuts::Action::CloseTab) || self.shortcut(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAB: TabId = 1;

    fn policy() -> Rc<Policy> {
        let https = HttpsRules {
            enabled: true,
            ..Default::default()
        };
        Policy::new(https, Queue::new())
    }

    fn navigation(id: u64, url: &str) -> Navigation {
        Navigation {
            id,
            url: url.into(),
            redirected: false,
            by_user: true,
            sends_form: false,
        }
    }

    fn redirection(id: u64, url: &str) -> Navigation {
        Navigation {
            redirected: true,
            ..navigation(id, url)
        }
    }

    #[test]
    fn the_view_of_the_blocker_only_opens_its_own_page() {
        const CONTROL: &str = "chrome-extension://aaaa/control.html";
        let policy = policy();
        let client = Client {
            source: Source::Blocker,
            policy: policy.clone(),
            queue: Queue::new(),
            wire: None,
        };
        let opens = |url| client.allow_navigation(&navigation(1, url));
        assert!(opens("about:blank"));
        assert!(!opens("chrome-extension://bbbb/page.html"));

        *policy.control.borrow_mut() = Some(CONTROL.into());
        assert!(opens(CONTROL));
        for other in [
            "about:blank",
            "chrome-extension://bbbb/control.html",
            "chrome-extension://aaaa/control.html?more",
            "https://site.example/",
        ] {
            assert!(!opens(other), "{other}");
        }
    }

    fn stops(policy: &Policy) -> Vec<Stop> {
        std::iter::from_fn(|| policy.queue.next())
            .filter_map(|event| match event {
                Event::Stopped(_, _, stop) => Some(stop),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_stopped_page_does_not_replace_the_one_of_the_user() {
        let policy = policy();
        let late = Navigation {
            by_user: false,
            sends_form: false,
            ..navigation(5, "http://page.test/")
        };
        assert!(!policy.check(TAB, &late));
        assert!(!policy.is_overtaken(TAB, late.id));
        policy.choose(TAB, "http://user.test/a|b");
        assert!(policy.is_overtaken(TAB, late.id));
        // The engine writes some characters in another way.
        assert!(!policy.check(TAB, &navigation(6, "http://user.test/a%7Cb")));
        assert!(policy.is_overtaken(TAB, late.id));
        assert!(!policy.is_overtaken(TAB, 6));
        policy.give_up(TAB);
        assert!(!policy.is_overtaken(TAB, late.id));
    }

    #[test]
    fn sites_cannot_send_the_visitor_back_and_forth() {
        let policy = policy();
        for (id, address) in [(1, "http://a.test/"), (2, "http://b.test/")] {
            assert!(!policy.check(TAB, &redirection(id, address)));
        }
        assert!(matches!(
            stops(&policy)[..],
            [Stop::Upgrade(_), Stop::Upgrade(_)]
        ));
        assert!(!policy.check(TAB, &redirection(3, "http://a.test/")));
        assert_eq!(stops(&policy), [Stop::Unavailable]);
        // Always another address.
        policy.forget(TAB);
        for id in 0..=MAX_UPGRADES as u64 {
            policy.check(TAB, &redirection(id, &format!("http://a.test/{id}")));
        }
        let stops = stops(&policy);
        assert_eq!(stops.len(), MAX_UPGRADES + 1);
        assert_eq!(stops.last(), Some(&Stop::Unavailable));
    }
}
