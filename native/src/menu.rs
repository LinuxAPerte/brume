//! The menus: what they offer, how the keyboard moves in them, and what each line does. `bars/menus.rs` draws them.

use serde_json::{Value, json};

use crate::{
    art::{Icon, icons},
    interface::Interface,
    page_menu,
    scene::Id,
    state::{Kind, State},
    tab_menu,
    texts::Texts,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKind {
    Main,
    /// A tab, or a pinned site with its tab when it has one.
    Tab {
        tab: Option<u32>,
        pin: Option<u32>,
    },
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
    pub branch: Option<Branch>,
}

/// The lines that one of its lines opens next to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Branch {
    /// The line that opened them.
    pub line: usize,
    /// The one that Enter runs, once the keyboard or the mouse is among them.
    pub current: Option<usize>,
    /// The mouse went somewhere else: they go away at this time.
    pub until: Option<u64>,
}

/// Time to reach the other lines when the mouse goes there straight, over the next line. The same as in `ui/menus.js`.
const CORNER: u64 = 300;

pub enum Line {
    Rule,
    /// The zoom of the page, with its three buttons.
    Zoom {
        percent: u64,
        is_disabled: bool,
    },
    Item(Item),
}

/// What is in front of a line.
#[derive(Clone, Copy)]
pub enum Mark {
    Icon(&'static Icon),
    /// Of a group of tabs.
    Colour(usize),
}

pub struct Item {
    pub label: String,
    pub mark: Mark,
    pub keys: String,
    pub is_disabled: bool,
    pub command: Value,
    /// The lines that it opens next to it, instead of its command.
    pub inside: Vec<Line>,
}

impl Item {
    pub const fn new(label: String, mark: Mark, command: Value) -> Self {
        Self {
            label,
            mark,
            keys: String::new(),
            is_disabled: false,
            command,
            inside: Vec::new(),
        }
    }
}

/// A key pressed while a menu is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKey {
    Up,
    Down,
    /// Opens the lines of the current one, and leaves them.
    Right,
    Left,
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
pub fn lines(state: &State, menu: &Menu, texts: Texts) -> Vec<Line> {
    match menu.kind {
        MenuKind::Main => main(state, texts),
        MenuKind::Tab { tab, pin } => tab_menu::lines(state, menu, (tab, pin), texts),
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
            keys: keys.replace("Maj", &texts.get("key.shift")),
            is_disabled: !is_enabled,
            ..Item::new(texts.get(&label), Mark::Icon(icon), run(name))
        })
    };
    let open = |panel: &str| json!({ "cmd": "open", "panel": panel });
    vec![
        action("new-tab", &icons::PLUS, "Ctrl T", true),
        action(
            "reopen-tab",
            &icons::ARROW_COUNTER_CLOCKWISE,
            "Ctrl Maj T",
            state.tabs.can_reopen,
        ),
        Line::Item(Item {
            keys: "Ctrl K".to_owned(),
            ..Item::new(
                texts.get("palette.title"),
                Mark::Icon(&icons::LIST_MAGNIFYING_GLASS),
                open("palette"),
            )
        }),
        Line::Item(Item::new(
            texts.get("overview.title"),
            Mark::Icon(&icons::GRID),
            open("overview"),
        )),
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
        action("capture", &icons::SCREENSHOT, "Ctrl Maj S", is_shown),
        action("print", &icons::PRINTER, "Ctrl P", is_shown),
        Line::Rule,
        action("bookmark", &icons::STAR, "Ctrl D", page.is_some()),
        action("downloads", &icons::DOWNLOAD_SIMPLE, "Ctrl J", true),
        action("settings", &icons::GEAR, "Ctrl ,", true),
    ]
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
            is_disabled,
            ..Item::new(texts.get(label), Mark::Icon(icon), command)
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
            branch: None,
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
        menu.map_or_else(Vec::new, |menu| lines(&self.state, menu, self.texts()))
    }

    /// Runs a line of the open menu, or opens the lines that it has.
    pub(crate) fn run_line(&mut self, index: usize) {
        if let Some(Line::Item(item)) = self.menu_lines().into_iter().nth(index) {
            if item.inside.is_empty() {
                self.run_item(item);
            } else {
                self.open_branch(index, None);
            }
        }
    }

    /// Runs one of the lines that another one opened.
    pub(crate) fn run_branch_line(&mut self, index: usize) {
        let branch = self.view.menu.as_ref().and_then(|menu| menu.branch);
        let lines = branch.map(|branch| inside(self.menu_lines(), branch.line));
        if let Some(Line::Item(item)) = lines.and_then(|lines| lines.into_iter().nth(index)) {
            self.run_item(item);
        }
    }

    fn run_item(&mut self, item: Item) {
        if item.is_disabled {
            return;
        }
        let is_of_page = self.is_page_menu();
        self.view.menu = None;
        self.send(json!({ "cmd": "focus-page" }));
        self.send(item.command);
        if is_of_page {
            // Brume forgets the menu, if the command did not do it.
            self.send(json!({ "cmd": "menu", "command": null }));
        }
    }

    fn open_branch(&mut self, line: usize, current: Option<usize>) {
        if let Some(menu) = &mut self.view.menu {
            menu.branch = Some(Branch {
                line,
                current,
                until: None,
            });
        }
    }

    /// What the user presses while a menu is open. The menu stays open on a letter that starts no line.
    pub fn menu_key(&mut self, key: MenuKey) {
        self.view.last_gesture = self.view.now;
        let Some(menu) = self.view.menu else {
            return;
        };
        let mut lines = self.menu_lines();
        // The keyboard is among the lines that another one opened.
        let branch = menu.branch.filter(|branch| branch.current.is_some());
        if let Some(branch) = branch {
            lines = inside(lines, branch.line);
        }
        let current = branch.map_or(menu.current, |branch| branch.current);
        let usable = usable(&lines);
        let rank = current.and_then(|current| usable.iter().position(|&index| index == current));
        let count = usable.len();
        if count == 0 {
            return self.leave_menu();
        }
        let chosen = match (key, current) {
            (MenuKey::Close | MenuKey::Next | MenuKey::Previous, _) => return self.leave_menu(),
            (MenuKey::Enter, Some(current)) if branch.is_some() => {
                return self.run_branch_line(current);
            }
            (MenuKey::Enter | MenuKey::Right, Some(current)) if has_lines(&lines, current) => {
                let first = self::usable(&inside(lines, current)).first().copied();
                return self.open_branch(current, first);
            }
            (MenuKey::Enter, Some(current)) => return self.run_line(current),
            (MenuKey::Left, _) => {
                if let (Some(branch), Some(menu)) = (branch, &mut self.view.menu) {
                    menu.current = Some(branch.line);
                    menu.branch = None;
                }
                return;
            }
            (MenuKey::Enter | MenuKey::Right, _) => return,
            (MenuKey::First, _) => 0,
            (MenuKey::Last, _) => count - 1,
            (MenuKey::Down, _) => rank.map_or(0, |rank| (rank + 1) % count),
            (MenuKey::Up, _) => rank.map_or(count - 1, |rank| (rank + count - 1) % count),
            (MenuKey::Letter(letter), _) => {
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
        let chosen = Some(usable[chosen]);
        if let Some(menu) = &mut self.view.menu {
            if let (Some(_), Some(branch)) = (branch, &mut menu.branch) {
                branch.current = chosen;
            } else {
                menu.current = chosen;
                menu.branch = None;
            }
        }
    }

    /// The mouse is over this part: the keyboard goes on from there.
    pub(crate) fn follow_in_menu(&mut self, over: Option<Id>) {
        let opening = match over {
            Some(Id::MenuLine(index)) => {
                Some(index).filter(|&index| has_lines(&self.menu_lines(), index))
            }
            _ => None,
        };
        let now = self.view.now;
        let Some(menu) = &mut self.view.menu else {
            return;
        };
        menu.current = match over {
            Some(Id::MenuLine(index)) => Some(index),
            _ => None,
        };
        let is_open = menu.branch.map(|branch| Some(branch.line) == opening);
        match (&mut menu.branch, opening) {
            (Some(branch), _) if matches!(over, Some(Id::BranchLine(_) | Id::BranchFrame)) => {
                branch.until = None;
                branch.current = match over {
                    Some(Id::BranchLine(index)) => Some(index),
                    _ => None,
                };
            }
            (Some(branch), Some(_)) if is_open == Some(true) => {
                branch.until = None;
                branch.current = None;
            }
            (_, Some(line)) => self.open_branch(line, None),
            (Some(branch), None) => {
                branch.current = None;
                branch.until.get_or_insert(now + CORNER);
            }
            (None, None) => {}
        }
    }

    /// The mouse left the lines that another one opened, and did not come back.
    pub(crate) fn follow_branch(&mut self) {
        let Some(menu) = &mut self.view.menu else {
            return;
        };
        let until = menu.branch.and_then(|branch| branch.until);
        if until.is_some_and(|until| until <= self.view.now) {
            menu.branch = None;
        }
    }

    /// When the open menu changes by itself.
    pub(crate) fn end_of_branch(&self) -> Option<u64> {
        self.view.menu.as_ref()?.branch?.until
    }
}

/// The lines that this one opens.
pub fn inside(lines: Vec<Line>, index: usize) -> Vec<Line> {
    match lines.into_iter().nth(index) {
        Some(Line::Item(item)) => item.inside,
        _ => Vec::new(),
    }
}

fn has_lines(lines: &[Line], index: usize) -> bool {
    matches!(lines.get(index), Some(Line::Item(item)) if !item.inside.is_empty())
}

/// Those that the keyboard goes through.
fn usable(lines: &[Line]) -> Vec<usize> {
    let is_usable = |line: &Line| matches!(line, Line::Item(item) if !item.is_disabled);
    (0..lines.len())
        .filter(|&index| is_usable(&lines[index]))
        .collect()
}
