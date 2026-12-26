//! The menus: what they offer, how the keyboard moves in them, and what each line does. `bars/menus.rs` draws them.

use serde_json::{Value, json};

use crate::{
    art::{Icon, icons},
    interface::Interface,
    page_menu,
    scene::Id,
    state::{Kind, State},
    texts::Texts,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKind {
    Main,
    Tab(u32),
    Bookmark(u32),
    Page,
}

/// A menu on the screen. Its corner is in the same units as the bars.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Menu {
    pub kind: MenuKind,
    pub x: f64,
    pub y: f64,
    /// `x` is its right side.
    pub is_end: bool,
    /// The line that Enter runs.
    pub current: Option<usize>,
}

pub enum Line {
    Rule,
    /// The zoom of the page, with its three buttons.
    Zoom {
        percent: u64,
        is_disabled: bool,
    },
    Item(Item),
}

pub struct Item {
    pub label: String,
    pub icon: &'static Icon,
    pub keys: String,
    pub is_disabled: bool,
    pub command: Value,
}

/// A key pressed while a menu is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKey {
    Up,
    Down,
    First,
    Last,
    /// The key Tab, alone and with Shift.
    Next,
    Previous,
    Enter,
    Close,
    Letter(char),
}

fn run(action: &str) -> Value {
    json!({ "cmd": "run", "action": action })
}

/// Nothing when what the menu is about is gone.
pub fn lines(state: &State, kind: MenuKind, texts: Texts) -> Vec<Line> {
    match kind {
        MenuKind::Main => main(state, texts),
        MenuKind::Tab(id) => tab(state, id, texts).unwrap_or_default(),
        MenuKind::Bookmark(id) => bookmark(state, id, texts).unwrap_or_default(),
        MenuKind::Page => state
            .menu
            .as_ref()
            .map_or_else(Vec::new, |menu| page_menu::lines(menu, texts)),
    }
}

fn main(state: &State, texts: Texts) -> Vec<Line> {
    let page = state.page.as_ref().filter(|page| page.kind == Kind::Page);
    let is_shown = page.is_some_and(|page| page.painted && page.problem.is_none());
    let action = |name: &str, icon, keys: &str, is_enabled: bool| {
        let label = match name {
            "bookmark" if page.is_some_and(|page| page.bookmark.is_some()) => {
                "action.bookmark-edit".to_owned()
            }
            _ => format!("action.{name}"),
        };
        Line::Item(Item {
            label: texts.get(&label),
            icon,
            keys: keys.replace("Maj", &texts.get("key.shift")),
            is_disabled: !is_enabled,
            command: run(name),
        })
    };
    vec![
        action("new-tab", &icons::PLUS, "Ctrl T", true),
        action(
            "reopen-tab",
            &icons::ARROW_COUNTER_CLOCKWISE,
            "Ctrl Maj T",
            state.tabs.can_reopen,
        ),
        Line::Item(Item {
            label: texts.get("palette.title"),
            icon: &icons::LIST_MAGNIFYING_GLASS,
            keys: "Ctrl K".to_owned(),
            is_disabled: false,
            command: json!({ "cmd": "open", "panel": "palette" }),
        }),
        Line::Rule,
        Line::Zoom {
            percent: page.map_or(100, |page| page.zoom.round() as u64),
            is_disabled: page.is_none(),
        },
        action("fullscreen", &icons::CORNERS_OUT, "F11", true),
        action("find", &icons::FILE_MAGNIFYING_GLASS, "Ctrl F", is_shown),
        action(
            "bubble",
            &icons::BUBBLE,
            "Ctrl Maj B",
            texts.is_linux && page.is_some(),
        ),
        action("print", &icons::PRINTER, "Ctrl P", is_shown),
        Line::Rule,
        action("bookmark", &icons::STAR, "Ctrl D", page.is_some()),
        action("downloads", &icons::DOWNLOAD_SIMPLE, "Ctrl J", true),
        action("settings", &icons::GEAR, "Ctrl ,", true),
    ]
}

fn tab(state: &State, id: u32, texts: Texts) -> Option<Vec<Line>> {
    let tab = state.tabs.list.iter().find(|tab| tab.id == id)?;
    let item = |label: &str, icon, is_disabled, command| {
        Line::Item(Item {
            label: texts.get(label),
            icon,
            keys: String::new(),
            is_disabled,
            command,
        })
    };
    let mut lines = Vec::new();
    if tab.kind == Kind::Page {
        let (label, icon) = if tab.muted {
            ("tab.unmute", &icons::SPEAKER_HIGH)
        } else {
            ("tab.mute", &icons::SPEAKER_SLASH)
        };
        lines = vec![
            item(
                "tab.duplicate",
                &icons::COPY,
                false,
                json!({ "cmd": "duplicate-tab", "id": id }),
            ),
            item(
                label,
                icon,
                false,
                json!({ "cmd": "mute-tab", "id": id, "muted": !tab.muted }),
            ),
            Line::Rule,
        ];
    }
    lines.extend([
        item(
            "tab.close",
            &icons::X,
            false,
            json!({ "cmd": "close-tab", "id": id }),
        ),
        item(
            "tab.close-others",
            &icons::CLOSE_OTHERS,
            state.tabs.list.len() < 2,
            json!({ "cmd": "close-other-tabs", "id": id }),
        ),
        Line::Rule,
        item(
            "action.reopen-tab",
            &icons::ARROW_COUNTER_CLOCKWISE,
            !state.tabs.can_reopen,
            run("reopen-tab"),
        ),
    ]);
    Some(lines)
}

fn bookmark(state: &State, id: u32, texts: Texts) -> Option<Vec<Line>> {
    let bookmark = state.bookmarks.iter().find(|known| known.id == id)?;
    let places = state.bookmarks.iter().enumerate();
    let neighbours: Vec<(usize, u32)> = places
        .filter(|(_, known)| known.folder == bookmark.folder)
        .map(|(place, known)| (place, known.id))
        .collect();
    let rank = neighbours.iter().position(|&(_, known)| known == id)?;
    let moved = |rank: Option<usize>| {
        let place = rank
            .and_then(|rank| neighbours.get(rank))
            .map(|&(place, _)| place);
        (
            place.is_none(),
            json!({ "cmd": "move-bookmark", "id": id, "index": place }),
        )
    };
    let item = |label: &str, icon, (is_disabled, command)| {
        Line::Item(Item {
            label: texts.get(label),
            icon,
            keys: String::new(),
            is_disabled,
            command,
        })
    };
    let open = json!({
        "cmd": "navigate", "input": bookmark.url, "newTab": true, "background": false,
    });
    let edit = json!({ "cmd": "open", "panel": "bookmark", "data": { "bookmark": id } });
    Some(vec![
        item("menu.open-link", &icons::PLUS, (false, open)),
        Line::Rule,
        item("bookmark.up", &icons::CARET_UP, moved(rank.checked_sub(1))),
        item("bookmark.down", &icons::CARET_DOWN, moved(Some(rank + 1))),
        item("bookmark.edit", &icons::PENCIL_SIMPLE, (false, edit)),
        item(
            "bookmark.remove",
            &icons::TRASH,
            (false, json!({ "cmd": "remove-bookmark", "id": id })),
        ),
    ])
}

impl Interface {
    pub const fn has_menu(&self) -> bool {
        self.view.menu.is_some()
    }

    pub(crate) fn open_menu(&mut self, kind: MenuKind, x: f64, y: f64, is_end: bool) {
        self.view.typing = None;
        self.close_panels();
        self.view.menu = Some(Menu {
            kind,
            x,
            y,
            is_end,
            current: None,
        });
    }

    /// The keyboard went somewhere else, or the menu is of no use any more.
    pub fn close_menu(&mut self) {
        let closed = self.view.menu.take();
        // The engine waits for an answer.
        if closed.is_some_and(|menu| menu.kind == MenuKind::Page) && self.state.menu.is_some() {
            self.send(json!({ "cmd": "menu", "command": null }));
        }
    }

    /// The menu of the page is what Brume says. The fields of the page of the interface show their own.
    pub(crate) fn follow_page_menu(&mut self) {
        let asked = self.state.menu.as_ref().filter(|menu| menu.in_page);
        if let Some((x, y)) = asked.map(|menu| (menu.target.x, menu.target.y)) {
            self.open_menu(MenuKind::Page, x, y, false);
            self.hold_menu(x, y);
        } else if self.is_page_menu() {
            self.view.menu = None;
        }
    }

    fn is_page_menu(&self) -> bool {
        let menu = self.view.menu.as_ref();
        menu.is_some_and(|menu| menu.kind == MenuKind::Page)
    }

    /// The user closes it: the page has the keyboard again.
    pub(crate) fn leave_menu(&mut self) {
        self.close_menu();
        self.send(json!({ "cmd": "focus-page" }));
    }

    fn menu_lines(&self) -> Vec<Line> {
        let menu = self.view.menu.as_ref();
        menu.map_or_else(Vec::new, |menu| lines(&self.state, menu.kind, self.texts()))
    }

    /// Runs a line of the open menu.
    pub(crate) fn run_line(&mut self, index: usize) {
        if let Some(Line::Item(item)) = self.menu_lines().into_iter().nth(index)
            && !item.is_disabled
        {
            let is_of_page = self.is_page_menu();
            self.view.menu = None;
            self.send(json!({ "cmd": "focus-page" }));
            self.send(item.command);
            if is_of_page {
                // Brume forgets the menu, if the command did not do it.
                self.send(json!({ "cmd": "menu", "command": null }));
            }
        }
    }

    /// What the user presses while a menu is open. The menu stays open on a letter that starts no line.
    pub fn menu_key(&mut self, key: MenuKey) {
        self.view.last_gesture = self.view.now;
        let Some(current) = self.view.menu.as_ref().map(|menu| menu.current) else {
            return;
        };
        let lines = self.menu_lines();
        let usable: Vec<usize> = (0..lines.len())
            .filter(|&index| matches!(&lines[index], Line::Item(item) if !item.is_disabled))
            .collect();
        let rank = current.and_then(|current| usable.iter().position(|&index| index == current));
        let count = usable.len();
        if count == 0 {
            return self.leave_menu();
        }
        let chosen = match key {
            MenuKey::Close | MenuKey::Next | MenuKey::Previous => return self.leave_menu(),
            MenuKey::Enter => {
                if let Some(current) = current {
                    self.run_line(current);
                }
                return;
            }
            MenuKey::First => 0,
            MenuKey::Last => count - 1,
            MenuKey::Down => rank.map_or(0, |rank| (rank + 1) % count),
            MenuKey::Up => rank.map_or(count - 1, |rank| (rank + count - 1) % count),
            MenuKey::Letter(letter) => {
                let starts = |rank: &usize| match &lines[usable[*rank]] {
                    Line::Item(item) => item
                        .label
                        .to_lowercase()
                        .starts_with(&letter.to_lowercase().collect::<String>()),
                    _ => false,
                };
                // The one after the current line comes first.
                let next = rank.map_or(0, |rank| rank + 1);
                let mut ranks = (0..count).map(|step| (next + step) % count);
                match ranks.find(starts) {
                    Some(rank) => rank,
                    None => return,
                }
            }
        };
        if let Some(menu) = &mut self.view.menu {
            menu.current = Some(usable[chosen]);
        }
    }

    /// The mouse is over this part: the keyboard goes on from there.
    pub(crate) fn follow_in_menu(&mut self, over: Option<Id>) {
        if let Some(menu) = &mut self.view.menu {
            menu.current = match over {
                Some(Id::MenuLine(index)) => Some(index),
                _ => None,
            };
        }
    }
}
