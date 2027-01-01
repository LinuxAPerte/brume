//! The panel of the site in front: its connection, what the user chose for it, and what it was given. `ui/site.js` is the
//! same panel in the web interface. `bars/site.rs` draws it.

use serde_json::{Value, json};

use crate::{
    art::{Icon, icons},
    interface::Interface,
    menu::MenuKey,
    scene::Id,
    state::{Kind, Page, State},
    texts::Texts,
};

/// Something that the user chooses for one site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Choice {
    Blocker,
    Turbo,
    /// Its data stays when Brume closes.
    Kept,
    /// It is not in the pictures of the screen.
    Veiled,
    /// It opens without encryption.
    Http,
}

/// A line of the panel, with its switch.
pub struct Line {
    pub choice: Choice,
    pub name: String,
    pub detail: String,
    pub is_on: bool,
    pub is_enabled: bool,
}

/// The panel while it is open.
#[derive(Debug, Default)]
pub struct Panel {
    /// Whose panel it is.
    origin: Option<String>,
    /// What Enter uses.
    pub current: Option<Id>,
    pub scroll: f64,
    /// The keyboard moved: its line must be in sight.
    pub is_followed: bool,
    /// The addresses that were blocked are listed.
    pub shows_hosts: bool,
    pub hosts_scroll: f64,
}

/// The page that the panel is about.
fn page(state: &State) -> Option<&Page> {
    state.page.as_ref().filter(|page| page.kind == Kind::Page)
}

/// The icon, the title and the detail of the connection.
pub fn connection(page: &Page) -> (&'static Icon, &'static str, &'static str) {
    let is_broken = |error: &str| error == "certificate";
    if page
        .problem
        .as_ref()
        .is_some_and(|problem| is_broken(&problem.error))
    {
        return (&icons::WARNING, "site.broken", "site.broken-detail");
    }
    match page.connection.as_str() {
        "secure" => (&icons::LOCK_SIMPLE, "site.secure", "site.secure-detail"),
        "insecure" => (
            &icons::LOCK_SIMPLE_OPEN,
            "site.insecure",
            "site.insecure-detail",
        ),
        "none" => (&icons::GLOBE, "site.none", "site.none-detail"),
        _ => (&icons::GLOBE, "site.local", "site.local-detail"),
    }
}

/// What the user can choose for this site. A page without a site has nothing.
pub fn lines(state: &State, texts: Texts) -> Vec<Line> {
    let Some(page) = page(state).filter(|page| page.site.is_some()) else {
        return Vec::new();
    };
    let settings = &state.settings;
    let line = |choice, name: &str, is_on: bool| Line {
        choice,
        name: texts.get(name),
        detail: texts.get(&format!("{name}-{}", if is_on { "on" } else { "off" })),
        is_on,
        // The engine of Linux cannot do them.
        is_enabled: settings.system != "linux",
    };
    let blocker = Line {
        choice: Choice::Blocker,
        name: texts.get("site.blocker"),
        detail: if !settings.blocker {
            texts.get("blocker.off-everywhere")
        } else if page.blocker_off {
            texts.get("blocker.off-here")
        } else {
            texts.count("blocker.count", page.blocked)
        },
        is_on: settings.blocker && !page.blocker_off,
        is_enabled: settings.blocker,
    };
    let mut kept = line(Choice::Kept, "site.keep", page.kept);
    kept.is_enabled = settings.forget_sites;
    if !settings.forget_sites {
        kept.detail = texts.get("site.keep-all");
    }
    let mut lines = vec![blocker, line(Choice::Turbo, "site.turbo", page.turbo)];
    lines.extend(settings.can_keep.then_some(kept));
    lines.push(line(Choice::Veiled, "site.veil", page.veiled));
    if page.http_allowed && settings.https_only {
        lines.push(Line {
            choice: Choice::Http,
            name: texts.get("site.http"),
            detail: texts.get("site.http-detail"),
            is_on: true,
            is_enabled: true,
        });
    }
    lines
}

/// The addresses that were blocked in the page, from the one that was asked for most.
pub fn hosts(state: &State) -> Vec<(&str, u64)> {
    let page = page(state).filter(|page| page.site.is_some());
    let hosts = page.map_or(&[][..], |page| &page.blocked_hosts);
    let mut hosts: Vec<(&str, u64)> = hosts
        .iter()
        .map(|(name, count)| (name.as_str(), *count))
        .collect();
    hosts.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
    hosts
}

/// What the user let the site do, or refused.
pub fn permissions(state: &State) -> Vec<(&str, bool)> {
    let answers = page(state).and_then(|page| page.permissions.as_ref());
    let answers = answers.into_iter().flatten();
    answers
        .map(|(name, &is_allowed)| (name.as_str(), is_allowed))
        .collect()
}

pub fn permission_icon(name: &str) -> &'static Icon {
    match name {
        "camera" => &icons::CAMERA,
        "microphone" => &icons::MICROPHONE,
        "location" => &icons::MAP_PIN,
        "notifications" => &icons::BELL,
        "clipboard" => &icons::COPY,
        _ => &icons::DOWNLOAD_SIMPLE,
    }
}

impl Interface {
    /// Opens the panel, or closes it. Only a page has one.
    pub fn toggle_site(&mut self) {
        if self.view.site.is_some() {
            return self.leave_panel();
        }
        let Some(page) = page(&self.state) else {
            return;
        };
        let origin = page.origin.clone();
        self.stop_typing();
        self.close_menu();
        self.close_panels();
        self.view.last_gesture = self.view.now;
        self.view.site = Some(Panel {
            origin,
            ..Panel::default()
        });
    }

    /// A page can go to another site by itself: what the user is about to press was not for that one.
    pub(crate) fn follow_site(&mut self) {
        let Some(panel) = &self.view.site else {
            return;
        };
        if page(&self.state).is_none_or(|page| page.origin != panel.origin) {
            return self.leave_panel();
        }
        let stops = self.site_stops();
        if let Some(panel) = &mut self.view.site {
            panel.current = panel.current.filter(|current| stops.contains(current));
        }
    }

    /// What Tab goes through.
    fn site_stops(&self) -> Vec<Id> {
        let has_hosts = !hosts(&self.state).is_empty();
        let shows_hosts = self
            .view
            .site
            .as_ref()
            .is_some_and(|panel| panel.shows_hosts);
        let mut stops = Vec::new();
        for line in lines(&self.state, self.texts()) {
            stops.extend(line.is_enabled.then_some(Id::Choice(line.choice)));
            if line.choice == Choice::Blocker && has_hosts {
                stops.push(Id::ShowHosts);
                stops.extend(shows_hosts.then_some(Id::Hosts));
            }
        }
        for rank in 0..permissions(&self.state).len() {
            stops.extend([Id::Permission(rank), Id::ForgetPermission(rank)]);
        }
        stops
    }

    /// What the user presses while the panel has the keyboard.
    pub(crate) fn site_key(&mut self, key: MenuKey) {
        /// A line of the addresses.
        const STEP: f64 = 24.0;
        self.view.last_gesture = self.view.now;
        let stops = self.site_stops();
        let Some(panel) = &mut self.view.site else {
            return;
        };
        let count = stops.len();
        let rank = panel
            .current
            .and_then(|current| stops.iter().position(|&id| id == current));
        let is_in_hosts = panel.current == Some(Id::Hosts);
        let next = match key {
            MenuKey::Close => return self.leave_panel(),
            MenuKey::Enter => {
                if let Some(current) = panel.current {
                    self.use_site(current);
                }
                return;
            }
            MenuKey::Up if is_in_hosts => return panel.hosts_scroll -= STEP,
            MenuKey::Down if is_in_hosts => return panel.hosts_scroll += STEP,
            MenuKey::Letter(_) | MenuKey::Right | MenuKey::Left => return,
            _ if count == 0 => return,
            MenuKey::First => 0,
            MenuKey::Last => count - 1,
            MenuKey::Down | MenuKey::Next => rank.map_or(0, |rank| (rank + 1) % count),
            MenuKey::Up | MenuKey::Previous => {
                rank.map_or(count - 1, |rank| (rank + count - 1) % count)
            }
        };
        panel.current = Some(stops[next]);
        panel.is_followed = true;
    }

    /// What a part of the panel does, with the mouse, the keyboard or a screen reader.
    pub(crate) fn use_site(&mut self, id: Id) {
        match id {
            Id::Choice(choice) => self.choose_for_site(choice),
            Id::ShowHosts => {
                if let Some(panel) = &mut self.view.site {
                    panel.shows_hosts = !panel.shows_hosts;
                    panel.hosts_scroll = 0.0;
                }
            }
            Id::Permission(rank) => self.answer_again(rank, |is_allowed| json!(!is_allowed)),
            Id::ForgetPermission(rank) => self.answer_again(rank, |_| Value::Null),
            _ => {}
        }
    }

    fn choose_for_site(&mut self, choice: Choice) {
        let mut lines = lines(&self.state, self.texts()).into_iter();
        let line = lines.find(|line| line.choice == choice && line.is_enabled);
        let (Some(line), Some(page)) = (line, page(&self.state)) else {
            return;
        };
        let is_on = !line.is_on;
        let (list, is_included) = match choice {
            Choice::Blocker => ("unblocked", !is_on),
            Choice::Turbo => ("turbo", is_on),
            Choice::Kept => ("kept", is_on),
            Choice::Veiled => ("veiled", is_on),
            Choice::Http => ("http", is_on),
        };
        let site = &page.site;
        self.send(
            json!({ "cmd": "set-site", "site": site, "list": list, "included": is_included }),
        );
        if matches!(choice, Choice::Blocker | Choice::Turbo) {
            self.send(json!({ "cmd": "run", "action": "reload" }));
        }
    }

    fn answer_again(&mut self, rank: usize, answer: impl Fn(bool) -> Value) {
        let origin = page(&self.state).map(|page| &page.origin);
        if let Some(&(permission, is_allowed)) = permissions(&self.state).get(rank) {
            let command = json!({
                "cmd": "set-permission", "origin": origin, "permission": permission, "allow": answer(is_allowed),
            });
            self.send(command);
        }
    }
}
