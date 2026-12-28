//! The bars that Brume draws itself, with the option `--native`. They are in the window before the engine
//! starts. What they do not have yet is in the page of the interface, which is opened when it is needed and
//! closed shortly after: see `helper`.

mod listener;

use std::{
    cell::{Cell, OnceCell, RefCell},
    path::Path,
    rc::Rc,
    time::Instant,
};

use brume_native::{Interface, Part, Rect, Theme};
use serde_json::{Value, json};

use self::listener::{Listener, moved};
use super::{
    App,
    closed::add_clock,
    helper::Helper,
    layout::Insets,
    queue::{Event, Queue},
    state::Outbox,
};
use crate::{
    engine::{ViewClient, ViewEvent, keys},
    platform::{
        self,
        field::TextField,
        shell,
        surface::{Button, Gesture, Pointer, Surface},
        window::Window,
    },
    storage::settings,
    ui::Icons,
};

pub struct Native {
    pub bars: Rc<Bars>,
    pub outbox: Outbox,
    pub helper: Helper,
}

impl Native {
    pub fn new(bars: Rc<Bars>) -> Self {
        Self {
            bars,
            outbox: Outbox::default(),
            helper: Helper::default(),
        }
    }
}

pub struct Bars {
    interface: RefCell<Interface>,
    surface: OnceCell<Surface>,
    /// What is above the page, and where it is.
    panel: OnceCell<Surface>,
    panel_place: Cell<Option<Rect>>,
    /// A menu, a list, a form or a question is open, and has the keyboard.
    has_keyboard: Cell<bool>,
    /// The user writes in the field of the system.
    has_field: Cell<bool>,
    /// The user writes there, or uses a menu or a list.
    is_busy: Cell<bool>,
    /// The notice of the full screen that was seen last.
    notice: Cell<Option<u32>>,
    field: OnceCell<TextField>,
    queue: Rc<Queue>,
    icons: Rc<Icons>,
    started: Instant,
}

impl Bars {
    /// Puts the bars in the window, which is not shown yet.
    pub fn open(
        window: &Window,
        client: super::policy::Client,
        theme: Theme,
        folder: &Path,
        icons: Rc<Icons>,
    ) -> platform::Result<Rc<Self>> {
        let bars = Rc::new(Self {
            interface: RefCell::new(Interface::new(
                pixels(window),
                scale(window),
                theme,
                shell::speaks_french(),
            )),
            surface: OnceCell::new(),
            panel: OnceCell::new(),
            panel_place: Cell::default(),
            has_keyboard: Cell::default(),
            has_field: Cell::default(),
            is_busy: Cell::default(),
            notice: Cell::default(),
            field: OnceCell::new(),
            queue: client.queue.clone(),
            icons,
            started: Instant::now(),
        });
        let is_still = shell::prefers_stillness();
        bars.interface.borrow_mut().set_still(is_still);
        bars.interface.borrow_mut().set_letters(shell::letters);
        let listener = |is_panel| {
            Rc::new(Listener {
                bars: Rc::downgrade(&bars),
                is_panel,
            })
        };
        let surface = window.create_surface(listener(false))?;
        let _ = bars.panel.set(window.create_panel(listener(true))?);
        let client: Rc<dyn ViewClient> = Rc::new(client);
        let field = window.create_field(folder, listener(false))?;
        keys::listen(surface.widget(), &client);
        keys::listen(field.widget(), &client);
        let _ = bars.field.set(field);
        surface.set_visible(true);
        let _ = bars.surface.set(surface);
        Ok(bars)
    }

    /// Milliseconds since the bars are there.
    fn elapsed(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    /// Follows what changed: asks for the drawing, and for the next wake up if something moves.
    fn settle(&self) {
        let mut interface = self.interface.borrow_mut();
        interface.set_time(self.elapsed());
        interface.arrange();
        let mut is_richer = false;
        for name in interface.take_wanted_icons() {
            let file = self.icons.kept(&name);
            interface.set_kept_icon(name, file.as_deref());
            is_richer = true;
        }
        if let Some(wanted) = interface.missing_look()
            && let Some(file) = self.icons.picture(wanted.0)
        {
            interface.set_look(wanted, &file);
            is_richer = true;
        }
        if is_richer {
            interface.arrange();
        }
        let changes = interface.take_changes();
        let requests = interface.take_requests();
        let next_move = interface.next_move();
        let (panel, panel_changes) = (interface.panel_area(), interface.take_panel_changes());
        let is_panel_used = interface.is_panel_used();
        let field = interface.field();
        let has_keyboard = interface.has_keyboard();
        let is_busy = interface.is_busy();
        drop(interface);
        if let Some(surface) = self.panel.get() {
            surface.set_reachable(is_panel_used);
        }
        self.show_panel(panel, &panel_changes);
        if let Some(shown) = self.field.get() {
            shown.show(field.as_ref());
        }
        if let Some(surface) = self.surface.get() {
            changes
                .into_iter()
                .for_each(|area| surface.invalidate(area));
            surface.set_alarm(next_move);
            surface.describe();
            // The field of a question has the keyboard before its buttons.
            let was_writing = self.has_field.replace(field.is_some());
            let is_new = !self.has_keyboard.replace(has_keyboard);
            if has_keyboard && field.is_none() && (is_new || was_writing) {
                surface.focus();
            }
        }
        self.has_keyboard.set(has_keyboard);
        if let Some(panel) = self.panel.get().filter(|_| panel.is_some()) {
            panel.describe();
        }
        requests.iter().for_each(|request| self.ask(request));
        if self.is_busy.replace(is_busy) && !is_busy {
            // What waited for this can come now.
            self.ask(&json!({ "cmd": "follow-bars" }));
        }
    }

    /// A command, in the words of the page of the interface.
    fn ask(&self, request: &Value) {
        let message = ViewEvent::Message(request.to_string());
        self.queue.push(Event::Interface(message));
    }

    fn show_panel(&self, place: Option<Rect>, changes: &[Rect]) {
        let former = self.panel_place.replace(place);
        let Some(surface) = self.panel.get() else {
            return;
        };
        let Some(place) = place else {
            if former.is_some() {
                surface.set_visible(false);
            }
            return;
        };
        if former != Some(place) {
            surface.set_bounds(place);
            surface.invalidate(Rect::new(0, 0, place.width(), place.height()));
        }
        if former.is_none() {
            surface.set_visible(true);
            surface.raise();
        }
        for &area in changes {
            surface.invalidate(moved(area, -place.left, -place.top));
        }
    }

    /// Something that the user asks for without the mouse.
    pub fn change(&self, change: impl FnOnce(&mut Interface)) {
        change(&mut self.interface.borrow_mut());
        self.settle();
    }

    pub fn is_typing(&self) -> bool {
        self.interface.borrow().field().is_some()
    }

    /// An answer of the browser to what the user types.
    pub fn answered(&self, message: &Value) {
        let mut interface = self.interface.borrow_mut();
        // A short message is counted from now, not from the last thing that moved.
        interface.set_time(self.elapsed());
        interface.answered(message);
        drop(interface);
        self.settle();
    }

    /// The user changed how the system or Brume looks.
    pub fn set_look(&self, theme: Theme, is_still: bool) {
        let mut interface = self.interface.borrow_mut();
        interface.set_theme(theme);
        interface.set_still(is_still);
        drop(interface);
        self.settle();
    }

    pub fn set_covered(&self, is_covered: bool) {
        self.interface.borrow_mut().set_covered(is_covered);
    }

    pub fn place(&self, window: &Window) {
        let size = pixels(window);
        if let Some(surface) = self.surface.get() {
            surface.set_bounds(Rect::new(0, 0, size.0, size.1));
        }
        self.interface.borrow_mut().resize(size, scale(window));
        self.settle();
    }

    /// The page was just put above everything else.
    pub fn raise_panel(&self) {
        if let Some(panel) = self
            .panel
            .get()
            .filter(|_| self.panel_place.get().is_some())
        {
            panel.raise();
            if let Some(field) = self.field.get() {
                field.follow();
            }
        }
    }

    /// What is above the page can be a window of its own, which does not follow by itself.
    pub fn window_moved(&self) {
        if let (Some(panel), Some(place)) = (self.panel.get(), self.panel_place.get()) {
            panel.set_bounds(place);
        }
        if let Some(field) = self.field.get() {
            field.follow();
        }
    }

    /// Clicks in the middle of a part, as the mouse does. Returns false when it is not there.
    pub fn press(&self, name: &str) -> bool {
        self.press_part(|part| part.id.to_string() == name)
    }

    fn press_part(&self, is_wanted: impl Fn(&Part) -> bool) -> bool {
        let is_there = {
            let mut interface = self.interface.borrow_mut();
            interface.set_time(self.elapsed());
            interface.use_part(is_wanted)
        };
        self.settle();
        is_there
    }

    pub fn parts(&self) -> Value {
        let interface = self.interface.borrow();
        let parts = interface.parts().map(|part| {
            let area = part.area;
            json!({
                "id": part.id.to_string(),
                "name": part.name,
                "area": [area.left, area.top, area.width(), area.height()],
                "enabled": part.is_enabled,
                "hasKeyboard": part.has_keyboard,
            })
        });
        parts.collect()
    }

    fn follow(&self, event: Pointer, gesture: Gesture) {
        {
            let mut interface = self.interface.borrow_mut();
            interface.set_time(self.elapsed());
            interface.set_gesture(gesture.lateness, gesture.is_finger);
            match event {
                Pointer::Moved(x, y) => interface.mouse_moved(x, y),
                Pointer::Left => interface.mouse_left(),
                Pointer::Lost => interface.mouse_lost(),
                Pointer::Wheel(steps) => interface.wheel_turned(steps),
                Pointer::Released(Button::Middle, x, y) => interface.middle_clicked(x, y),
                Pointer::Released(Button::Right, x, y) => interface.right_clicked(x, y),
                Pointer::Pressed(Button::Left, x, y) => interface.mouse_pressed(x, y),
                Pointer::Released(Button::Left, x, y) => interface.mouse_released(x, y),
                _ => return,
            }
        }
        self.settle();
    }

    pub fn focus(&self) {
        if let Some(surface) = self.surface.get() {
            surface.focus();
        }
    }

    /// The window is in front again, or for the first time: what the user was writing goes on. Returns false when they were
    /// not writing.
    pub fn focus_field(&self) -> bool {
        let field = self.field.get().filter(|_| self.is_typing());
        field.inspect(|field| field.focus()).is_some()
    }

    /// A letter that came to the window while the keyboard was on its way to the field.
    pub fn write(&self, letter: char) {
        if let Some(field) = self.field.get().filter(|_| self.is_typing()) {
            field.insert(letter);
        }
    }

    pub fn is_busy(&self) -> bool {
        self.is_busy.get()
    }

    /// Something shows what the other tabs look like.
    pub fn shows_other_pages(&self) -> bool {
        self.interface.borrow().shows_other_pages()
    }

    pub fn has_keyboard(&self) -> bool {
        self.has_keyboard.get()
    }

    /// A click in the page gave it the keyboard: a question takes it back, and what the user opened is closed.
    pub fn page_has_keyboard(&self) {
        if self.interface.borrow().has_question() {
            self.focus();
        } else {
            self.change(Interface::close_panels);
        }
    }

    /// Space that the bars use around the page, in logical pixels.
    pub fn insets(&self, window: &Window) -> Insets {
        let (page, scale) = (self.interface.borrow().page_area(), scale(window));
        let (width, height) = pixels(window);
        let logical = |length: i32| f64::from(length) / scale;
        Insets {
            left: logical(page.left),
            top: logical(page.top),
            right: logical(width - page.right),
            bottom: logical(height - page.bottom),
        }
    }
}

/// Size of the window in pixels of the screen.
fn pixels(window: &Window) -> (i32, i32) {
    let (width, height) = window.client_size();
    let physical = |length: i32| (f64::from(length) * window.density()).round() as i32;
    (physical(width), physical(height))
}

/// Pixels of the screen for a logical one.
fn scale(window: &Window) -> f64 {
    window.scale() * window.density()
}

impl App {
    pub(super) fn theme_of_bars(&self) -> Theme {
        if let Some(contrast) = self.window.contrast() {
            return Theme::Contrast(contrast);
        }
        let is_dark = match self.settings.theme {
            settings::Theme::System => shell::prefers_dark(),
            settings::Theme::Light => false,
            settings::Theme::Dark => true,
        };
        if is_dark { Theme::Dark } else { Theme::Light }
    }

    /// Gives the bars the parts of the state that changed, then the page the place that they leave.
    pub(super) fn publish_to_bars(&mut self, parts: &super::state::Parts) {
        let Some(mut native) = self.native.take() else {
            return;
        };
        let bars = native.bars.clone();
        self.deliver(
            &mut native.outbox,
            parts,
            &["bookmarks", "vault", "import"],
            &|part, value| {
                let mut value = value.clone();
                if part == "tabs" {
                    add_clock(&mut value["closedToday"]);
                }
                // The state is ours: a part that cannot be read is a programming error.
                let read = bars.interface.borrow_mut().receive(part, value);
                debug_assert!(read.is_ok(), "{part}: {read:?}");
            },
        );
        let missing = bars.interface.borrow().missing_icons();
        for (tab, version) in missing {
            if let Some(file) = self.icons.of_tab(tab) {
                bars.interface.borrow_mut().set_icon(tab, version, &file);
            }
        }
        let missing = bars.interface.borrow().missing_picture();
        if let Some(wanted) = missing
            && let Some(file) = self.icons.picture(wanted.0)
        {
            bars.interface.borrow_mut().set_picture(wanted, &file);
        }
        bars.set_covered(self.outbox.ready);
        bars.settle();
        if !self.outbox.ready {
            self.layout.is_typing = bars.is_typing();
        }
        self.native = Some(native);
        self.follow_bars();
    }

    /// The page of the interface says itself where the page goes while it is there: it can show more bars.
    pub(super) fn follow_bars(&mut self) {
        if let (Some(native), false) = (&self.native, self.outbox.ready) {
            let insets = native.bars.insets(&self.window);
            if self.insets() != insets {
                self.set_insets(insets, self.is_fullscreen());
            }
        }
    }
}
