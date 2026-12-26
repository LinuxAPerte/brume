//! Tells the screen readers what Brume draws itself: the parts, their names and their states. They can use a part, which
//! does what a click does. Nothing is built until one of them asks.

use std::{cell::RefCell, collections::HashSet};

use accesskit::{
    Action, ActionHandler, ActionRequest, ActivationHandler, Live, Node, NodeId, Rect as Bounds,
    Role, TreeId, TreeInfo, TreeUpdate,
};
use accesskit_windows::Adapter;
use brume_native::{Id, Part, Rect, Role as Kind};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

use crate::platform::surface::Client;

/// Says to a surface that a part is used. Its number comes with it.
pub const USED: u32 = WM_APP + 1;

/// The numbers of the parts are larger.
const ROOT: NodeId = NodeId(0);
const TABS: NodeId = NodeId(1);
const CHOICE: NodeId = NodeId(2);
const MENU: NodeId = NodeId(3);

pub struct Reader(RefCell<Adapter>);

impl Reader {
    /// Must be ready before the first question.
    pub fn new(surface: HWND) -> Self {
        let user = User(surface.0 as isize);
        Self(RefCell::new(Adapter::new(surface, false, user)))
    }

    /// Answers `WM_GETOBJECT`.
    pub fn answer(&self, w: WPARAM, l: LPARAM, client: &dyn Client) -> Option<LRESULT> {
        let mut first = First(client);
        // The answer itself can ask again: nothing must be borrowed by then.
        let answer = self.0.borrow_mut().handle_wm_getobject(w, l, &mut first);
        answer.map(Into::into)
    }

    /// Something may have changed.
    pub fn follow(&self, client: &dyn Client) {
        let events = self.0.borrow_mut().update_if_active(|| tree(client));
        if let Some(events) = events {
            events.raise();
        }
    }

    pub fn has_keyboard(&self, has_keyboard: bool) {
        let events = self.0.borrow_mut().update_window_focus_state(has_keyboard);
        if let Some(events) = events {
            events.raise();
        }
    }
}

struct First<'a>(&'a dyn Client);

impl ActivationHandler for First<'_> {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        Some(tree(self.0))
    }
}

/// The surface, for what comes from another thread.
struct User(isize);

impl ActionHandler for User {
    fn do_action(&mut self, request: ActionRequest) {
        let is_click = request.action == Action::Click;
        if is_click || request.action == Action::Focus {
            let surface = HWND(self.0 as *mut _);
            let part = WPARAM(request.target_node.0 as usize);
            let click = LPARAM(is_click.into());
            // SAFETY: plain call without pointers. A window that is gone refuses the message.
            let _ = unsafe { PostMessageW(Some(surface), USED, part, click) };
        }
    }
}

/// Follows the message `USED`. Windows also gives the keyboard to a part before it uses it: only a field takes it, a
/// button would be pressed twice, or by somebody who only reads it.
pub fn follow_use(client: &dyn Client, part: WPARAM, click: LPARAM) {
    let number = part.0 as u64;
    let is_field = |part: &Part| part.role == Kind::Field && part.id.number() == number;
    if click.0 != 0 || client.parts().iter().any(is_field) {
        client.used(number);
    }
}

fn tree(client: &dyn Client) -> TreeUpdate {
    let mut seen = HashSet::new();
    let mut parts = client.parts();
    // A part that has the number of another one would break the tree.
    parts.retain(|part| part.role != Kind::None && seen.insert(part.id));
    let is_list = parts.iter().any(|part| part.role == Kind::Option);
    let mut root = Node::new(if is_list { Role::ListBox } else { Role::Pane });
    root.set_label("Brume");
    let mut tabs = Node::new(Role::TabList);
    let mut menu = Node::new(Role::Menu);
    // The line of the menu, or the button of the question, that the keyboard is on.
    let mut focus = ROOT;
    let mut nodes = Vec::new();
    for part in &parts {
        let id = NodeId(part.id.number());
        match part.role {
            Kind::Tab => tabs.push_child(id),
            Kind::Item => menu.push_child(id),
            _ => root.push_child(id),
        }
        if part.has_keyboard || part.role == Kind::Item && part.is_selected {
            focus = id;
        }
        nodes.push((id, described(part)));
    }
    if !tabs.children().is_empty() {
        let areas = parts.iter().filter(|part| part.role == Kind::Tab);
        tabs.set_bounds(bounds(
            areas.fold(Rect::default(), |all, part| all.around(part.area)),
        ));
        root.push_child(TABS);
        nodes.push((TABS, tabs));
    }
    if !menu.children().is_empty() {
        root.push_child(MENU);
        nodes.push((MENU, menu));
    }
    // The keyboard stays in the field while the lines of the list are chosen: the one that Enter opens is said aloud.
    let mut choices = parts.iter().filter(|part| part.role == Kind::Option);
    if let Some(chosen) = choices.find(|part| part.is_selected) {
        let mut choice = Node::new(Role::Status);
        choice.set_value(chosen.name.as_str());
        choice.set_live(Live::Polite);
        root.push_child(CHOICE);
        nodes.push((CHOICE, choice));
    }
    nodes.push((ROOT, root));
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(ROOT)),
        tree_id: TreeId::ROOT,
        focus,
    }
}

fn bounds(area: Rect) -> Bounds {
    Bounds {
        x0: area.left.into(),
        y0: area.top.into(),
        x1: area.right.into(),
        y1: area.bottom.into(),
    }
}

fn described(part: &Part) -> Node {
    let mut node = Node::new(match part.role {
        Kind::Tab => Role::Tab,
        Kind::Field if matches!(part.id, Id::Address | Id::Search) => Role::UrlInput,
        Kind::Field if part.id == Id::Password => Role::PasswordInput,
        Kind::Field => Role::TextInput,
        Kind::Option => Role::ListBoxOption,
        Kind::Item => Role::MenuItem,
        Kind::Status => Role::Status,
        Kind::Check => Role::CheckBox,
        Kind::Button | Kind::None => Role::Button,
    });
    node.set_label(part.name.as_str());
    node.set_bounds(bounds(part.area));
    if matches!(part.role, Kind::Tab | Kind::Option) {
        node.set_selected(part.is_selected);
    }
    if part.role == Kind::Check {
        node.set_toggled(part.is_selected.into());
    }
    if part.role == Kind::Field {
        node.set_value(part.value.as_str());
    }
    if part.role == Kind::Status {
        node.set_live(Live::Polite);
    }
    if part.role == Kind::Item && !part.value.is_empty() {
        node.set_keyboard_shortcut(part.value.as_str());
    }
    if part.is_enabled {
        node.add_action(Action::Click);
    } else {
        node.set_disabled();
    }
    node
}
