//! What the mouse does on the bars, and what Brume is then asked to do.

use serde_json::{Value, json};

use crate::{
    column::Column,
    geometry::Rect,
    guard::Hand,
    interface::Interface,
    menu::MenuKind,
    scene::{Id, Part},
    state::{State, Tab},
};

/// Distance before a press becomes a move.
const DRAG_DISTANCE: f64 = 5.0;
/// What one step of the wheel moves.
const WHEEL_STEP: f64 = 100.0;
/// How far the mouse goes, by accident, while a menu opens under it.
const TREMBLE: i32 = 2;
/// Milliseconds that the mouse stays on a tab before a press is likely.
const APPROACH: u64 = 80;

/// A tab held by the mouse.
#[derive(Debug, Clone, Copy)]
struct Held {
    id: u32,
    start: i32,
    is_moving: bool,
    /// The last place asked for.
    index: Option<usize>,
}

#[derive(Debug, Default)]
pub struct Mouse {
    place: Option<(i32, i32)>,
    held: Option<Held>,
    /// A sleeping tab under the mouse, and when its page is worth opening. No time: it was already asked for.
    approach: Option<(u32, Option<u64>)>,
    /// Where a menu opened under the mouse. The keyboard chooses its line until the mouse leaves this place.
    menu_place: Option<(i32, i32)>,
    /// A part is used without the mouse.
    is_hand: bool,
}

impl Interface {
    pub fn mouse_moved(&mut self, x: i32, y: i32) {
        // The systems also say that it moved when something changes under it.
        let has_moved = self.mouse.place.replace((x, y)) != Some((x, y));
        if has_moved {
            self.view.last_gesture = self.view.now;
        }
        if self.mouse.held.is_some() && self.move_tab(x, y) {
            return;
        }
        let above = self.panel.scene.at(x, y);
        let over = above.or_else(|| self.scene.at(x, y));
        let over = over.filter(|part| part.is_enabled);
        let mut over = over.map(|part| part.id);
        if self.view.menu.is_some() || self.has_panel() {
            // Nothing else answers while a menu or a panel is open.
            over = over.filter(|_| above.is_some());
        }
        self.view.hover = over;
        let at = self.view.hand_time();
        self.guard.moved(over, (x, y), self.units, at);
        let is_near =
            |(left, top): (i32, i32)| (x - left).abs() <= TREMBLE && (y - top).abs() <= TREMBLE;
        if self.mouse.menu_place.is_some_and(is_near) {
            return;
        }
        self.mouse.menu_place = None;
        // The keyboard may have chosen another line since.
        if has_moved {
            self.follow_in_menu(over);
        }
    }

    /// A menu opens under the mouse, at a place in the units of the style.
    pub(crate) fn hold_menu(&mut self, x: f64, y: f64) {
        self.mouse.menu_place = Some((self.units.pixels(x), self.units.pixels(y)));
    }

    /// Presses a part for the keyboard, or for a screen reader. Returns false when it is not there.
    pub fn use_part(&mut self, is_wanted: impl Fn(&Part) -> bool) -> bool {
        let part = self.parts().find(|part| is_wanted(part));
        let Some((id, area)) = part.map(|part| (part.id, part.area)) else {
            return false;
        };
        if matches!(id, Id::Download(_) | Id::UseDownload(..)) {
            // Its line can be out of sight, above or under the others.
            self.press_list(id);
            return true;
        }
        if self.view.form.is_some() && id.is_of_form() {
            // The list of the folders can hide it.
            self.use_form(id);
            return true;
        }
        if self.view.site.is_some() && id.is_of_site() {
            self.use_site(id);
            return true;
        }
        if let (Id::Result(index), true) = (id, self.view.palette.is_some()) {
            // Its line can be out of sight.
            self.run_found(index, false, false);
            return true;
        }
        if matches!(id, Id::Account(_)) {
            // Its line can be out of sight.
            self.press_account(id);
            return true;
        }
        if let Id::MullvadStep(step) = id {
            // The same.
            self.use_mullvad(step);
            return true;
        }
        let (x, y) = (
            i32::midpoint(area.left, area.right),
            i32::midpoint(area.top, area.bottom),
        );
        self.mouse.is_hand = true;
        self.mouse_moved(x, y);
        self.mouse_pressed(x, y);
        // What the press changes can move everything.
        self.arrange();
        self.mouse_released(x, y);
        self.mouse.is_hand = false;
        true
    }

    fn hand(&self) -> Hand {
        if self.mouse.is_hand || self.view.is_finger {
            Hand::Still
        } else {
            Hand::Mouse
        }
    }

    /// Moves the tab that is held as soon as the mouse passes the middle of another one. Returns false while it
    /// is only a press.
    fn move_tab(&mut self, x: i32, y: i32) -> bool {
        let is_vertical = self.state.settings.is_vertical();
        let position = if is_vertical { y } else { x };
        let Some(mut held) = self.mouse.held else {
            return false;
        };
        held.is_moving |=
            f64::from((position - held.start).abs()) >= DRAG_DISTANCE * self.units.scale;
        if held.is_moving {
            let middle = |area: Rect| {
                if is_vertical {
                    i32::midpoint(area.top, area.bottom)
                } else {
                    i32::midpoint(area.left, area.right)
                }
            };
            let State { tabs, settings, .. } = &self.state;
            // Among those on the screen: the simple style does not show them all, nor in the same order.
            let movable = self.scene.parts.iter().filter_map(|part| match part.id {
                Id::Tab(id) if settings.is_simple() && tabs.has_fixed_place(id) => None,
                Id::Tab(id) => Some((id, middle(part.area))),
                _ => None,
            });
            let is_before = |&(id, middle): &(u32, i32)| id != held.id && middle < position;
            let index = movable.clone().filter(is_before).count();
            let current = movable.map(|(id, _)| id).position(|id| id == held.id);
            if held.index.or(current) != Some(index) {
                held.index = Some(index);
                self.send(json!({ "cmd": "move-tab", "id": held.id, "index": index }));
            }
        }
        self.mouse.held = Some(held);
        held.is_moving
    }

    pub fn mouse_left(&mut self) {
        if self.mouse.held.is_none() {
            self.view.hover = None;
        }
    }

    /// Another program took the mouse.
    pub fn mouse_lost(&mut self) {
        self.mouse.held = None;
        self.view.pressed = None;
        self.view.hover = None;
    }

    /// `steps` is positive towards the user.
    pub fn wheel_turned(&mut self, steps: f64) {
        if self.view.hover == Some(Id::PagePicture) {
            return self.leave_picture();
        }
        self.view.last_gesture = self.view.now;
        if let Some(asking) = &mut self.view.asking
            && matches!(self.view.hover, Some(Id::Question))
        {
            asking.scroll += steps * 3.0;
        } else if let Some(list) = &mut self.view.list {
            if self.view.hover.is_some() {
                list.scroll += steps * WHEEL_STEP;
            }
        } else if let Some(form) = &mut self.view.form {
            if let Some(folders) = &mut form.folders {
                folders.scroll += steps * WHEEL_STEP;
            }
        } else if let Some(panel) = &mut self.view.site {
            match self.view.hover {
                Some(Id::Hosts | Id::Host(_)) => panel.hosts_scroll += steps * WHEEL_STEP,
                _ => panel.scroll += steps * WHEEL_STEP,
            }
        } else if let Some(panel) = &mut self.view.accounts {
            panel.scroll += steps * WHEEL_STEP;
        } else if let Some(panel) = &mut self.view.mullvad {
            panel.scroll += steps * WHEEL_STEP;
        } else if let Some(palette) = &mut self.view.palette {
            palette.scroll += steps * WHEEL_STEP;
        } else if self.is_on_tabs() {
            self.view.tabs_scroll += steps * WHEEL_STEP;
        } else {
            self.view.page_scroll += steps * WHEEL_STEP;
        }
    }

    pub fn middle_clicked(&mut self, x: i32, y: i32) {
        self.mouse_moved(x, y);
        if let Some(Id::Tab(id) | Id::CloseTab(id) | Id::MuteTab(id)) = self.view.hover {
            self.send(json!({ "cmd": "close-tab", "id": id }));
        } else if let Some(Id::OpenBookmark(id)) = self.view.hover {
            self.open_bookmark(id, true);
        } else if let Some(Id::Column(Column::Pin(id))) = self.view.hover {
            self.close_pin(id);
        }
    }

    /// Opens the menu of a tab, or the one of the window.
    pub fn right_clicked(&mut self, x: i32, y: i32) {
        if self.view.menu.is_some() {
            return self.leave_menu();
        }
        self.mouse_moved(x, y);
        if self.has_panel() {
            if self.panel.scene.at(x, y).is_none() {
                self.leave_panel();
            }
            return;
        }
        if self.open_card(x, y) {
            return;
        }
        match self.view.hover {
            Some(Id::Tab(id) | Id::CloseTab(id) | Id::MuteTab(id)) => {
                self.open_menu_at(MenuKind::Tab(id), x, y);
            }
            Some(Id::OpenBookmark(id) | Id::BookmarkMenu(id)) => {
                self.open_menu_at(MenuKind::Bookmark(id), x, y);
            }
            Some(Id::Drag) => self.send(json!({ "cmd": "window", "action": "menu" })),
            _ => {}
        }
    }

    /// The page of a sleeping tab is opened when the mouse rests on it: it is there sooner.
    pub(crate) fn follow_approach(&mut self) {
        let over = match self.view.hover {
            Some(Id::Tab(id)) => {
                let is_closed = |tab: &Tab| tab.id == id && tab.sleep == "closed";
                self.state.tabs.list.iter().any(is_closed).then_some(id)
            }
            _ => None,
        };
        let now = self.view.now;
        self.mouse.approach = match (over, self.mouse.approach) {
            (None, _) => None,
            (Some(id), Some((same, time))) if id == same => match time {
                Some(time) if time <= now => {
                    self.send(json!({ "cmd": "approach-tab", "id": id }));
                    Some((id, None))
                }
                time => Some((id, time)),
            },
            (Some(id), _) => Some((id, Some(now + APPROACH))),
        };
        if let Some((_, Some(time))) = self.mouse.approach {
            let left = (time - now) as u32;
            self.next_move = Some(self.next_move.map_or(left, |next| next.min(left)));
        }
    }

    pub fn mouse_pressed(&mut self, x: i32, y: i32) {
        self.view.last_gesture = self.view.now;
        self.mouse_moved(x, y);
        let hand = self.hand();
        self.view.pressed = self.view.hover.filter(|&id| self.may_press(id, hand));
        // The user has seen it.
        self.view.is_held &= !self.has_question();
        if self.view.menu.is_some() {
            if self.panel.scene.at(x, y).is_none() {
                self.leave_menu();
            }
            return;
        }
        if self.has_panel() {
            if self.panel.scene.at(x, y).is_none() {
                self.leave_panel();
            }
            return;
        }
        let is_kept = matches!(
            self.view.hover,
            Some(
                Id::Address
                    | Id::Search
                    | Id::Result(_)
                    | Id::Find
                    | Id::FindPrevious
                    | Id::FindNext
                    | Id::FindCase
                    | Id::CloseFind
            )
        );
        if (self.view.typing.is_some() || self.view.is_held) && !is_kept {
            self.stop_typing();
            self.view.is_held = false;
            self.send(json!({ "cmd": "focus-page" }));
        }
        match self.view.hover {
            Some(Id::Tab(id)) => {
                let is_vertical = self.state.settings.is_vertical();
                self.mouse.held = Some(Held {
                    id,
                    start: if is_vertical { y } else { x },
                    is_moving: false,
                    index: None,
                });
                self.send(json!({ "cmd": "select-tab", "id": id }));
            }
            Some(Id::Drag) => self.send(json!({ "cmd": "drag", "area": "move" })),
            Some(Id::TopEdge) => self.send(json!({ "cmd": "drag", "area": "resize-top" })),
            Some(Id::PagePicture) => self.leave_picture(),
            _ => {}
        }
    }

    pub fn mouse_released(&mut self, x: i32, y: i32) {
        self.mouse.held = None;
        self.mouse_moved(x, y);
        let pressed = self.view.pressed.take();
        if let Some(id) = pressed.filter(|_| pressed == self.view.hover)
            && self.may_press(id, self.hand())
        {
            // One press, one answer: the same button can be there again at once.
            self.guard.used(id, self.view.now);
            self.press(id);
        }
    }

    /// What a button does.
    fn press(&mut self, id: Id) {
        let run = |action: &str| json!({ "cmd": "run", "action": action });
        let window = |action: &str| json!({ "cmd": "window", "action": action });
        let open = |panel: &str| json!({ "cmd": "open", "panel": panel });
        let is_loading = self.state.page.as_ref().is_some_and(|page| page.loading);
        let command = match id {
            Id::NewTab => run("new-tab"),
            Id::Back => run("back"),
            Id::CutWire => run("cut-wire"),
            Id::Forward => run("forward"),
            Id::Reload => run(if is_loading { "stop" } else { "reload" }),
            Id::Zoom | Id::ZoomReset => run("zoom-reset"),
            Id::Minimize => window("minimize"),
            Id::Maximize => window("maximize"),
            Id::Close => window("close"),
            Id::CloseTab(id) => json!({ "cmd": "close-tab", "id": id }),
            Id::MuteTab(id) => {
                let mut tabs = self.state.tabs.list.iter();
                let is_muted = tabs.any(|tab| tab.id == id && tab.muted);
                json!({ "cmd": "mute-tab", "id": id, "muted": !is_muted })
            }
            Id::Collapse => {
                let is_collapsed = !self.state.settings.sidebar_collapsed;
                json!({ "cmd": "set", "change": { "sidebarCollapsed": is_collapsed } })
            }
            Id::Address | Id::Search => run("focus-address"),
            Id::Find | Id::FindPrevious | Id::FindNext | Id::FindCase | Id::CloseFind => {
                return self.use_find(id);
            }
            Id::Result(index) if self.view.palette.is_some() => {
                return self.run_found(index, false, false);
            }
            Id::Result(index) => return self.choose(index),
            Id::OpenBookmark(id) => return self.open_bookmark(id, false),
            Id::BookmarkMenu(bookmark) => {
                let area = self
                    .scene
                    .part(id)
                    .map(|part| part.area)
                    .unwrap_or_default();
                return self.open_menu_at(MenuKind::Bookmark(bookmark), area.left, area.bottom);
            }
            Id::Moving => {
                json!({ "cmd": "open", "panel": "section", "data": { "section": "moving" } })
            }
            Id::Site | Id::Blocked => open("site"),
            Id::Veil if self.state.window.veil.as_deref() == Some("site") => open("site"),
            Id::Veil => run("veil"),
            Id::Logins => open("logins"),
            Id::Bookmark => open("bookmark"),
            Id::Mullvad => open("mullvad"),
            Id::Downloads => open("downloads"),
            Id::Menu => {
                let area = self.scene.part(id).map(|part| part.area);
                let logical = |length: i32| f64::from(length) / self.units.scale;
                let right = logical(area.unwrap_or_default().right);
                let top = logical(self.page_area().top);
                return self.open_menu(MenuKind::Main, right, top, true);
            }
            Id::MenuLine(index) => return self.run_line(index),
            Id::ZoomIn => run("zoom-in"),
            Id::ZoomOut => run("zoom-out"),
            Id::CloseToast
            | Id::AllowSealed
            | Id::CloseSealed
            | Id::OpenBlocked
            | Id::CloseBlocked => return self.answer_notice(id),
            Id::Remember | Id::Accept | Id::Agree | Id::Refuse | Id::Written | Id::Password => {
                return self.answer_question(id);
            }
            Id::ForgetDownloads | Id::Download(_) | Id::UseDownload(..) => {
                return self.use_list(id);
            }
            Id::Entry(_)
            | Id::ShowFolders
            | Id::KnownFolder(_)
            | Id::RemoveBookmark
            | Id::LeaveForm
            | Id::SaveBookmark => return self.use_form(id),
            Id::Choice(_) | Id::ShowHosts | Id::Permission(_) | Id::ForgetPermission(_) => {
                return self.use_site(id);
            }
            Id::Account(_) => return self.fill(id),
            Id::Column(part) => return self.use_column(part),
            Id::MullvadStep(step) => return self.use_mullvad(step),
            Id::Drag
            | Id::TopEdge
            | Id::Tab(_)
            | Id::SiteFrame
            | Id::PagePicture
            | Id::SiteName
            | Id::SiteConnection
            | Id::Hosts
            | Id::Host(_)
            | Id::AccountsFrame
            | Id::AccountsTitle
            | Id::MullvadFrame
            | Id::MullvadText
            | Id::PaletteFrame
            | Id::Palette
            | Id::MenuFrame
            | Id::ListFrame
            | Id::DownloadRow(_)
            | Id::FileText(..)
            | Id::FormFrame
            | Id::FormTitle
            | Id::FoldersFrame
            | Id::Notice
            | Id::Bubble
            | Id::Fullscreen
            | Id::FindResult
            | Id::QuestionFrame
            | Id::Question => return,
        };
        self.send(command);
    }

    fn open_bookmark(&mut self, id: u32, background: bool) {
        let mut bookmarks = self.state.bookmarks.iter();
        if let Some(url) = bookmarks
            .find(|known| known.id == id)
            .map(|known| &known.url)
        {
            let command = json!({
                "cmd": "navigate", "input": url, "newTab": background, "background": background,
            });
            self.send(command);
        }
    }

    fn open_menu_at(&mut self, kind: MenuKind, x: i32, y: i32) {
        let logical = |length: i32| f64::from(length) / self.units.scale;
        self.open_menu(kind, logical(x), logical(y), false);
    }

    pub(crate) fn send(&mut self, command: Value) {
        self.requests.push(command);
    }
}
