//! The command palette: the open tabs, the bookmarks and what Brume can do, found by their names. `ui/palette.js` is the
//! same in the web interface, and `ui/actions.js` holds its actions. `bars/palette.rs` draws it.

use serde_json::{Value, json};

use crate::{
    art::{Icon, icons},
    dates,
    interface::Interface,
    state::{Closed, Kind, State, Tab},
    suggest::{self, Found, Run, Sign},
    texts::Texts,
    typing::{FieldKey, Typing},
};

/// The palette while it is open. The user always writes in it.
#[derive(Debug, Default)]
pub struct Palette {
    pub text: String,
    /// The line that Enter runs.
    pub current: usize,
    pub scroll: f64,
    /// The keyboard moved: its line must be in sight.
    pub is_followed: bool,
}

pub struct Group<'a> {
    pub title: String,
    pub found: Vec<Found<'a>>,
}

/// What Brume can do now.
fn actions(state: &State, texts: Texts) -> Vec<Found<'static>> {
    let page = state.page.as_ref().filter(|page| page.kind == Kind::Page);
    let has_page = page.is_some();
    let is_shown = page.is_some_and(|page| page.painted && page.problem.is_none());
    let is_kept = page.is_some_and(|page| page.bookmark.is_some());
    let is_veiled = state.window.veil.as_deref() == Some("window");
    let (is_vertical, blocks) = (state.settings.is_vertical(), state.settings.blocker);
    let run = |action: &str| json!({ "cmd": "run", "action": action });
    let set = |change: Value| json!({ "cmd": "set", "change": change });
    let section =
        |name: &str| json!({ "cmd": "open", "panel": "section", "data": { "section": name } });
    let is_simple = state.settings.is_simple();
    let is_in_use = |tab: &&Tab| Some(tab.id) == state.tabs.active;
    let in_use = state.tabs.list.iter().find(is_in_use);
    let can_group = is_simple && in_use.is_some_and(|tab| tab.pin.is_none());
    let mut groups = state.tabs.groups.iter();
    let group = match groups.find(|group| in_use.and_then(|tab| tab.group) == Some(group.id)) {
        Some(group) if group.is_folded => "group.unfold",
        Some(_) => "group.fold",
        None => "group.new",
    };
    let usual = |name: &str, icon: &'static Icon, keys: &str| {
        (format!("action.{name}"), icon, keys.to_owned(), run(name))
    };
    let named = |name: &str, icon: &'static Icon, keys: &str, action: &str| {
        (format!("action.{name}"), icon, keys.to_owned(), run(action))
    };
    let switch = |name: &str, icon: &'static Icon, command: Value| {
        (format!("action.{name}"), icon, String::new(), command)
    };
    let bookmark = if is_kept { "bookmark-edit" } else { "bookmark" };
    let veil = if is_veiled { "veil-off" } else { "veil" };
    let (layout, icon, side) = if is_vertical {
        ("layout-top", &icons::BROWSER, "horizontal")
    } else {
        ("layout-side", &icons::SIDEBAR_SIMPLE, "vertical")
    };
    let blocker = if blocks { "blocker-off" } else { "blocker-on" };
    let all = [
        (true, usual("new-tab", &icons::PLUS, "Ctrl T")),
        (true, usual("close-tab", &icons::X, "Ctrl W")),
        (
            state.tabs.can_reopen,
            usual("reopen-tab", &icons::ARROW_COUNTER_CLOCKWISE, "Ctrl Maj T"),
        ),
        (has_page, usual("reload", &icons::ARROW_CLOCKWISE, "Ctrl R")),
        (
            has_page,
            named(bookmark, &icons::STAR, "Ctrl D", "bookmark"),
        ),
        (
            texts.is_linux && has_page,
            usual("bubble", &icons::BUBBLE, "Ctrl Maj B"),
        ),
        (
            can_group,
            (
                group.to_owned(),
                &icons::GROUP,
                "Alt Maj G".to_owned(),
                run("group"),
            ),
        ),
        (
            is_shown,
            usual("find", &icons::FILE_MAGNIFYING_GLASS, "Ctrl F"),
        ),
        (is_shown, usual("capture", &icons::SCREENSHOT, "Ctrl Maj S")),
        (is_shown, usual("print", &icons::PRINTER, "Ctrl P")),
        (true, usual("fullscreen", &icons::CORNERS_OUT, "F11")),
        (
            !texts.is_linux,
            named(veil, &icons::EYE_SLASH, "F9", "veil"),
        ),
        (true, usual("downloads", &icons::DOWNLOAD_SIMPLE, "Ctrl J")),
        (true, usual("settings", &icons::GEAR, "Ctrl ,")),
        (
            is_simple,
            switch(
                "overview",
                &icons::GRID,
                json!({ "cmd": "open", "panel": "overview" }),
            ),
        ),
        (
            true,
            switch(layout, icon, set(json!({ "tabLayout": side }))),
        ),
        (
            true,
            switch(
                blocker,
                &icons::SHIELD_CHECK,
                set(json!({ "blocker": !blocks })),
            ),
        ),
        (true, switch("moving", &icons::SUITCASE, section("moving"))),
        (true, switch("passwords", &icons::KEY, section("passwords"))),
        (
            true,
            switch(
                "mullvad",
                &icons::TUNNEL,
                json!({ "cmd": "open", "panel": "mullvad" }),
            ),
        ),
    ];
    let offered = all.into_iter().filter(|(is_offered, _)| *is_offered);
    offered
        .map(|(_, (label, icon, keys, command))| Found {
            sign: Sign::Icon(icon),
            title: texts.get(&label),
            detail: String::new(),
            // This key is not called the same in both languages.
            hint: keys.replace("Maj", &texts.get("key.shift")),
            run: Run::Command(command),
        })
        .collect()
}

/// Where a tab is, in the simple style.
fn place_of(state: &State, tab: &Tab, texts: Texts) -> Option<String> {
    let group = state
        .tabs
        .groups
        .iter()
        .find(|group| tab.group == Some(group.id));
    let places = [
        tab.pin.map(|_| texts.get("tab.is-pinned")),
        group.map(|group| texts.group(&group.name)),
        (tab.sleep == "closed").then(|| texts.get("tab.is-asleep")),
    ];
    let places: Vec<String> = places.into_iter().flatten().collect();
    (!places.is_empty()).then(|| places.join(", "))
}

fn time_of(closed: &Closed, texts: Texts) -> String {
    let (key, time) = if closed.is_today {
        (
            "tab.closed-at",
            dates::time(closed.local_time, texts.is_french),
        )
    } else {
        (
            "tab.closed-on",
            dates::said(closed.local_time, texts.is_french),
        )
    };
    texts.get(key).replace("{time}", &time)
}

/// What the palette offers for a text, in order. A group without anything is left out.
pub fn groups<'a>(state: &'a State, text: &str, texts: Texts) -> Vec<Group<'a>> {
    let is_empty = text.trim().is_empty();
    let is_simple = state.settings.is_simple();
    let plain = |mut found: Vec<Found<'a>>| {
        for item in &mut found {
            // The title of the group already says it.
            item.hint.clear();
            if let Sign::Tab(tab) = item.sign
                && is_simple
            {
                item.detail = place_of(state, tab, texts).unwrap_or_else(|| item.detail.clone());
            }
            if let Sign::Closed(closed) = item.sign {
                item.detail = time_of(closed, texts);
            }
        }
        found
    };
    let tabs = suggest::best(
        suggest::tabs(state, texts),
        text,
        if is_empty { 5 } else { 6 },
    );
    let closed = suggest::closed_tabs(state);
    let closed = suggest::best(closed, text, if is_empty { 4 } else { 5 });
    let closed_title = if state.tabs.closed_today.iter().all(|closed| closed.is_today) {
        "palette.closed-today"
    } else {
        "palette.closed-lately"
    };
    let tab_groups = suggest::best(suggest::tab_groups(state, texts), text, 5);
    let bookmarks = if is_empty {
        Vec::new()
    } else {
        suggest::best(suggest::bookmarks(state, texts), text, 6)
    };
    let actions = actions(state, texts).into_iter();
    let actions = suggest::best(actions, text, if is_empty { 20 } else { 6 });
    let web = if is_empty {
        Vec::new()
    } else {
        let typed = suggest::itself(&Typing::default(), text, &state.settings.search_name, texts);
        vec![if is_simple {
            let title = texts.get("palette.look-up");
            Found {
                sign: Sign::Icon(&icons::GLOBE),
                title: title.replace("{text}", text.trim()),
                detail: String::new(),
                ..typed
            }
        } else {
            typed
        }]
    };
    let tabs_title = if is_simple {
        "palette.open-tabs"
    } else {
        "palette.tabs"
    };
    let (closed, tab_groups) = if is_simple {
        (plain(closed), tab_groups)
    } else {
        Default::default()
    };
    let all = [
        (tabs_title, plain(tabs)),
        ("palette.groups", tab_groups),
        (closed_title, closed),
        ("palette.bookmarks", plain(bookmarks)),
        ("palette.actions", actions),
        ("palette.web", web),
    ];
    let shown = all.into_iter().filter(|(_, found)| !found.is_empty());
    shown
        .map(|(title, found)| Group {
            title: texts.get(title),
            found,
        })
        .collect()
}

/// The tab that the current line would show, with its title. Only the simple style looks at it.
pub fn chosen<'a>(
    state: &State,
    groups: &'a [Group<'a>],
    current: usize,
) -> Option<(&'a Tab, &'a str)> {
    let found = groups.iter().flat_map(|group| &group.found).nth(current)?;
    match found.sign {
        Sign::Tab(tab) if state.settings.is_simple() => Some((tab, &found.title)),
        _ => None,
    }
}

impl Interface {
    /// Opens the palette, or closes it.
    pub fn toggle_palette(&mut self) {
        if self.view.palette.is_some() {
            self.leave_panel();
        } else {
            self.open_palette();
        }
    }

    /// Opens it, empty.
    pub fn open_palette(&mut self) {
        self.stop_typing();
        self.close_menu();
        self.close_panels();
        self.view.last_gesture = self.view.now;
        self.view.palette = Some(Palette::default());
        self.typings += 1;
    }

    fn count_in_palette(&self) -> usize {
        let palette = self.view.palette.as_ref();
        palette.map_or(0, |palette| {
            let groups = groups(&self.state, &palette.text, self.texts());
            groups.iter().map(|group| group.found.len()).sum()
        })
    }

    /// A tab can go away while the palette is open.
    pub(crate) fn follow_palette(&mut self) {
        let last = self.count_in_palette().saturating_sub(1);
        if let Some(palette) = &mut self.view.palette {
            palette.current = palette.current.min(last);
        }
    }

    pub(crate) fn palette_typed(&mut self, text: &str) {
        self.view.last_gesture = self.view.now;
        self.view.palette = Some(Palette {
            text: text.to_owned(),
            ..Palette::default()
        });
    }

    /// Returns false when the field keeps the key.
    pub(crate) fn palette_key(&mut self, key: FieldKey) -> bool {
        self.view.last_gesture = self.view.now;
        let count = self.count_in_palette();
        let Some(palette) = &mut self.view.palette else {
            return false;
        };
        let current = palette.current;
        match key {
            FieldKey::Up | FieldKey::Down if count > 0 => {
                let step = if key == FieldKey::Down { 1 } else { count - 1 };
                palette.current = (current + step) % count;
                palette.is_followed = true;
            }
            FieldKey::Up | FieldKey::Down => return false,
            // The field is all that the keyboard uses here.
            FieldKey::Next | FieldKey::Previous => {}
            FieldKey::Enter { control, alt, .. } => self.run_found(current, control, alt),
            FieldKey::Escape => self.leave_panel(),
        }
        true
    }

    /// Runs a line. The palette goes away first: what it runs can open something else.
    pub(crate) fn run_found(&mut self, index: usize, control: bool, alt: bool) {
        let Some(palette) = &self.view.palette else {
            return;
        };
        let groups = groups(&self.state, &palette.text, self.texts());
        let mut found = groups.into_iter().flat_map(|group| group.found);
        if let Some(run) = found.nth(index).map(|found| found.run) {
            self.leave_panel();
            self.open_found(run, control, alt);
        }
    }
}
