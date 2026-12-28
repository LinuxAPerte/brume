//! The interface as a whole: what it knows, what it shows, and what it answers to the mouse.

use std::mem;

use serde_json::{Value, json};

use crate::{
    asking::Asking,
    bars,
    bookmark::Form,
    canvas::{Canvas, Clip},
    find::Find,
    fonts::Fonts,
    gallery::Gallery,
    geometry::{Rect, Units},
    group_list::GroupList,
    guard::{Guard, Layer},
    list::List,
    menu::{self, Menu},
    mouse::Mouse,
    mullvad::{self, Probing},
    notices::Toast,
    palette::Palette,
    pen::Pen,
    scene::{Id, Part, Scene},
    scrolls::Scrolls,
    site,
    state::{Kind, State},
    texts::Texts,
    theme::Theme,
    typing::Typing,
    vault,
};

/// What only the interface knows.
#[derive(Debug, Default)]
pub struct View {
    pub hover: Option<Id>,
    pub pressed: Option<Id>,
    /// The tab whose card is shown, and the top of its line, in pixels.
    pub look: Option<(u32, i32)>,
    pub group: Option<GroupList>,
    /// The part that has the keyboard, when it must be seen.
    pub focus: Option<Id>,
    pub tabs_scroll: f64,
    /// The same for the page of a new tab.
    pub page_scroll: f64,
    /// When the user last did something.
    pub last_gesture: u64,
    /// The active tab has changed: it must be in sight.
    pub follows_tab: bool,
    /// The user types an address.
    pub typing: Option<Typing>,
    pub find: Option<Find>,
    pub menu: Option<Menu>,
    /// The list of the downloads is open.
    pub list: Option<List>,
    /// The form of a bookmark is open.
    pub form: Option<Form>,
    /// The panel of the site is open.
    pub site: Option<site::Panel>,
    /// The accounts saved for the page are listed.
    pub accounts: Option<vault::Panel>,
    /// The panel of the Mullvad mode is open.
    pub mullvad: Option<mullvad::Panel>,
    /// What the user was writing in went away by itself: the keyboard waits in the bars, and nothing hears it.
    pub is_held: bool,
    /// The command palette is open.
    pub palette: Option<Palette>,
    /// The user wants this mode: is its proxy there?
    pub probing: Option<Probing>,
    /// The files that were lost, and that the user has seen in this list.
    pub known_failures: Vec<u32>,
    pub toast: Option<Toast>,
    pub asking: Option<Asking>,
    /// The user does something else in the bars, and comes back to it.
    pub hidden_question: Option<Asking>,
    /// Changes with each question and each answer: the same button is then another one.
    pub question_turn: u32,
    /// Milliseconds since the start of the interface.
    pub now: u64,
    /// Milliseconds between the gesture that is read and `now`.
    pub lateness: u32,
    /// It was made on a touch screen.
    pub is_finger: bool,
    /// When the stroke changed.
    pub mood_since: u64,
    /// The window is used, and the user did not turn the animations off.
    pub may_move: bool,
    /// Nobody did anything for a while: nothing moves until the next gesture, so that a window that nobody
    /// touches costs nothing.
    pub is_resting: bool,
}

/// Milliseconds without a gesture before everything stays still.
const REST: u64 = 15_000;

impl View {
    pub const fn moves(&self) -> bool {
        self.may_move && !self.is_resting
    }

    /// When the user made the gesture that is read.
    pub const fn hand_time(&self) -> u64 {
        self.now.saturating_sub(self.lateness as u64)
    }

    /// Whatever the user looks for: something for the companion to do.
    pub fn is_looking(&self) -> bool {
        self.is_searching() || self.palette.is_some() || self.find.is_some()
    }

    /// What is typed is an address, or words for a search.
    pub fn is_searching(&self) -> bool {
        let text = self
            .typing
            .as_ref()
            .and_then(|typing| typing.text.as_deref());
        text.is_some_and(|text| !text.trim().is_empty())
    }
}

/// What is above the page. It has its own place in the window.
#[derive(Debug, Default)]
pub(crate) struct Above {
    pub scene: Scene,
    area: Option<Rect>,
    changed: Vec<Rect>,
}

pub struct Interface {
    pub(crate) state: State,
    pub(crate) view: View,
    pub(crate) scene: Scene,
    pub(crate) fonts: Fonts,
    pub(crate) gallery: Gallery,
    mood: &'static str,
    is_still: bool,
    pub(crate) is_covered: bool,
    /// The picture of a page is above it, and answers the mouse.
    pub(crate) has_picture: bool,
    /// Milliseconds before something moves by itself.
    pub(crate) next_move: Option<u32>,
    pub(crate) theme: Theme,
    /// How many times the user started to type.
    pub(crate) typings: u32,
    pub(crate) units: Units,
    /// In pixels of the screen.
    pub(crate) size: (i32, i32),
    page: Rect,
    speaks_french: bool,
    changed: Vec<Rect>,
    pub(crate) panel: Above,
    pub(crate) requests: Vec<Value>,
    pub(crate) mouse: Mouse,
    pub(crate) guard: Guard,
    /// The tab that was brought in sight when it became the active one.
    followed: Option<u32>,
}

impl Interface {
    /// `speaks_french` is about the system: the settings can say otherwise.
    pub fn new(size: (i32, i32), scale: f64, theme: Theme, speaks_french: bool) -> Self {
        Self {
            state: State::default(),
            view: View::default(),
            scene: Scene::default(),
            fonts: Fonts::new(),
            gallery: Gallery::default(),
            mood: "",
            is_still: false,
            is_covered: false,
            has_picture: false,
            next_move: None,
            theme,
            typings: 0,
            units: Units::new(scale),
            size,
            page: Rect::default(),
            speaks_french,
            changed: vec![Rect::new(0, 0, size.0, size.1)],
            panel: Above::default(),
            requests: Vec::new(),
            guard: Guard::default(),
            mouse: Mouse::default(),
            followed: None,
        }
    }

    /// A part of the state, as the web interface receives it.
    pub fn receive(&mut self, part: &str, value: Value) -> serde_json::Result<()> {
        self.state.set(part, value)?;
        if part == "tabs" {
            self.gallery
                .keep(self.state.tabs.list.iter().map(|tab| tab.id));
        } else if part == "bookmarks" {
            let bookmarks = self.state.bookmarks.iter();
            self.gallery
                .keep_bookmarks(bookmarks.filter_map(|bookmark| bookmark.icon.as_deref()));
        } else if part == "menu" {
            self.follow_page_menu();
        }
        Ok(())
    }

    pub fn resize(&mut self, size: (i32, i32), scale: f64) {
        if (self.size, self.units.scale) == (size, scale) {
            return;
        }
        if self.units.scale != scale {
            self.fonts.clear();
        }
        self.size = size;
        self.units = Units::new(scale);
        self.changed = vec![Rect::new(0, 0, size.0, size.1)];
    }

    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// Puts everything in its place again. Call it once after a group of changes.
    pub fn arrange(&mut self) {
        let is_used = self.state.window.focused && !self.is_still && !self.is_covered;
        let mood = bars::mood(&self.state, self.view.is_looking());
        self.view.follows_tab = self.followed != self.state.tabs.active;
        let was_writing = self.is_writing();
        if self.view.follows_tab {
            // A page can bring a tab to the front: what the user types is not for it. The user calls `leave_all` first.
            self.close_menu();
            self.close_find();
            self.close_panels_of_page();
        }
        let page = self.state.page.as_ref();
        if !page.is_some_and(|page| page.kind == Kind::Page && page.problem.is_none()) {
            self.close_find();
        }
        let is_lost = |menu: &Menu| menu::lines(&self.state, menu, self.texts()).is_empty();
        if self.view.menu.as_ref().is_some_and(is_lost) {
            self.leave_menu();
        }
        self.followed = self.state.tabs.active;
        self.forget_old_toast();
        self.follow_list();
        self.follow_form();
        self.follow_site();
        self.follow_accounts();
        self.follow_mullvad();
        self.follow_palette();
        self.follow_branch();
        self.follow_look();
        self.follow_group_list();
        self.follow_question(was_writing);
        self.follow_picture();
        let has_come_back = is_used && !self.view.may_move;
        if mood != self.mood || self.view.follows_tab || has_come_back {
            self.view.last_gesture = self.view.now;
        }
        if mood != self.mood {
            self.mood = mood;
            self.view.mood_since = self.view.now;
        }
        self.view.may_move = is_used;
        self.view.is_resting = self.view.now.saturating_sub(self.view.last_gesture) >= REST;
        let scale = self.units.scale;
        let (width, height) = (
            f64::from(self.size.0) / scale,
            f64::from(self.size.1) / scale,
        );
        let mut pen = Pen {
            units: self.units,
            colors: self.colors(),
            texts: self.texts(),
            state: &self.state,
            view: &self.view,
            gallery: &self.gallery,
            fonts: &self.fonts,
            next_move: None,
            scrolls: Scrolls::default(),
            anchor: None,
            scene: Scene::default(),
            clip: Clip::sharp(Rect::new(0, 0, self.size.0, self.size.1)),
            frame: None,
            strength: 1.0,
            field: None,
            width,
            height,
            is_narrow: width <= bars::NARROW,
        };
        let page = bars::draw(&mut pen, width, height);
        let scene = mem::take(&mut pen.scene);
        let panel = bars::panel(&mut pen, page).map(|area| self.units.rect(area));
        self.next_move = pen.next_move;
        let (scrolls, over) = (pen.scrolls, pen.scene);
        scrolls.keep(&mut self.view);
        let page = self.units.rect(page);
        let former = mem::replace(&mut self.page, page);
        if former != page && !former.is_empty() {
            // Something here took its place, or gave it back.
            self.send(json!({ "cmd": "follow-bars" }));
        }
        let former = self.changed.len();
        for area in scene.changes(&self.scene) {
            self.changed.push(area);
        }
        let is_waiting = self.changed.len() > former;
        self.scene = scene;
        let former = self.panel.changed.len();
        self.panel.changed.extend(over.changes(&self.panel.scene));
        let is_panel_waiting = self.panel.changed.len() > former;
        self.panel.scene = over;
        self.panel.area = panel;
        self.has_picture = self.panel.scene.part(Id::PagePicture).is_some();
        let layers = [
            Layer {
                parts: &self.scene.parts,
                is_over: false,
                is_waiting,
            },
            Layer {
                parts: &self.panel.scene.parts,
                is_over: true,
                is_waiting: is_panel_waiting,
            },
        ];
        let is_in_front = self.state.window.focused;
        self.guard.follow(&layers, self.view.now, is_in_front);
        self.follow_time();
        if self.leave_lost_field() || self.hold_lost_keyboard(was_writing) {
            self.arrange();
        }
    }

    pub(crate) fn texts(&self) -> Texts {
        Texts {
            is_french: match self.state.settings.language.as_str() {
                "french" => true,
                "english" => false,
                _ => self.speaks_french,
            },
            is_linux: self.state.settings.system == "linux",
        }
    }

    /// The time that passed since the start. Call `arrange` after it.
    pub fn set_time(&mut self, milliseconds: u64) {
        self.view.now = milliseconds;
        self.set_gesture(0, false);
    }

    /// The next gesture was made this many milliseconds before the time, with a finger or not.
    pub fn set_gesture(&mut self, lateness: u32, is_finger: bool) {
        self.view.lateness = lateness;
        self.view.is_finger = is_finger;
    }

    /// The bars, or what is above the page, have just been drawn.
    pub fn drawn(&mut self, is_over: bool) {
        self.guard.drawn(is_over, self.view.now);
    }

    /// Milliseconds before something moves by itself. Without one, nothing has to wake up.
    pub const fn next_move(&self) -> Option<u32> {
        self.next_move
    }

    /// The user turned the animations of the system off.
    pub fn set_still(&mut self, is_still: bool) {
        self.is_still = is_still;
    }

    /// The icon of the site of a tab, as a PNG file.
    pub fn set_icon(&mut self, tab: u32, version: u32, file: &[u8]) {
        self.gallery.set_icon(tab, version, file);
    }

    /// The icons that the state names and that were not given yet, as the tab and the version.
    pub fn missing_icons(&self) -> Vec<(u32, u32)> {
        let tabs = self.state.tabs.list.iter();
        tabs.filter_map(|tab| Some((tab.id, tab.icon?)))
            .filter(|&(tab, version)| !self.gallery.has_icon(tab, version))
            .collect()
    }

    /// The icons of the bookmarks that came in sight, as the names of their files. Give each one, then call `arrange`.
    pub fn take_wanted_icons(&self) -> impl Iterator<Item = String> + use<> {
        self.gallery.take_wanted().into_iter()
    }

    /// Nothing for a file that cannot be read: the letter of the bookmark stays.
    pub fn set_kept_icon(&mut self, name: String, file: Option<&[u8]>) {
        self.gallery.set_kept_icon(name, file);
    }

    /// The areas that must be drawn again since the last call.
    pub fn take_changes(&mut self) -> Vec<Rect> {
        std::mem::take(&mut self.changed)
    }

    /// Draws the part of the window that `canvas` holds.
    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        self.scene.draw(canvas, &self.fonts);
    }

    /// What is above the page, and the space around it that the page keeps.
    pub const fn panel_area(&self) -> Option<Rect> {
        self.panel.area
    }

    /// A menu, a panel or a question is open: it has the keyboard until it is closed.
    pub const fn has_keyboard(&self) -> bool {
        self.view.menu.is_some()
            || self.has_panel()
            || self.view.asking.is_some()
            || self.view.is_held
    }

    /// The user opened one of the panels.
    pub(crate) const fn has_panel(&self) -> bool {
        let view = &self.view;
        let is_of_page = view.form.is_some() || view.site.is_some() || view.accounts.is_some();
        is_of_page || view.list.is_some() || view.mullvad.is_some() || view.palette.is_some()
    }

    /// Something else is shown, or the page has the keyboard.
    pub fn close_panels(&mut self) {
        self.close_panels_of_page();
        self.view.palette = None;
        self.view.is_held = false;
    }

    /// All but the palette, which is for every page.
    fn close_panels_of_page(&mut self) {
        self.view.list = None;
        self.view.form = None;
        self.view.site = None;
        self.view.accounts = None;
        self.view.mullvad = None;
    }

    /// The user closes them, and goes back to the page.
    pub(crate) fn leave_panel(&mut self) {
        self.close_panels();
        self.send(json!({ "cmd": "focus-page" }));
    }

    /// The user writes, or uses a menu or a panel: nothing that a page does may take the keyboard away.
    pub fn is_busy(&self) -> bool {
        let is_searching = self.view.find.as_ref().is_some_and(|find| find.is_writing);
        self.view.typing.is_some() || is_searching || self.view.menu.is_some() || self.has_panel()
    }

    /// The notice of the full screen that is drawn above the page.
    pub fn notice(&self) -> Option<u32> {
        self.state.window.notice.as_ref().map(|notice| notice.id)
    }

    /// The same as `take_changes` for what is above the page, also in pixels of the window.
    pub fn take_panel_changes(&mut self) -> Vec<Rect> {
        std::mem::take(&mut self.panel.changed)
    }

    /// The pixels that nothing covers stay as they are.
    pub fn draw_panel(&self, canvas: &mut Canvas<'_>) {
        self.panel.scene.draw(canvas, &self.fonts);
    }

    /// The commands to run, in the words of the web interface.
    pub fn take_requests(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.requests)
    }

    /// Where the page goes.
    pub const fn page_area(&self) -> Rect {
        self.page
    }

    /// What can be used, for the tests and the screen readers.
    pub fn parts(&self) -> impl Iterator<Item = &Part> {
        self.scene.parts.iter().chain(&self.panel.scene.parts)
    }

    /// The same, only for the bars or for what is above the page. In pixels of the window.
    /// The lines of a menu and a question are with the bars, which have the keyboard meanwhile.
    pub fn parts_of(&self, is_panel: bool) -> Vec<Part> {
        let (bars, panel) = (&self.scene.parts, &self.panel.scene.parts);
        match (is_panel, self.has_keyboard()) {
            (false, false) => bars.clone(),
            (false, true) => bars.iter().chain(panel).cloned().collect(),
            (true, false) => panel.clone(),
            (true, true) => Vec::new(),
        }
    }

    pub fn part(&self, id: Id) -> Option<&Part> {
        self.scene.part(id).or_else(|| self.panel.scene.part(id))
    }
}
