//! The window. It stays open from the first question to the last message, and its content changes.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use gtk::{cairo, gdk, glib::ControlFlow, prelude::*};

use super::{
    Answer, Dialog, Result,
    canvas::{Canvas, measure},
    cards,
    colors::Palette,
    controls::{self, STYLE},
    events,
    look::{Look, has_animations, load_fonts},
    motion::{Goal, Motion},
    page::{self, Area, Page, Part},
    paint::{self, Scene},
    pictures::Pictures,
    progress::Progress,
};

/// Points taken by the bars of the desktop and by the title, which nobody tells.
const AROUND: i32 = 100;

thread_local! {
    static WINDOW: RefCell<Option<Rc<Window>>> = const { RefCell::new(None) };
}

struct Shown {
    dialog: Dialog,
    page: Page,
    controls: Vec<(Part, gtk::Widget)>,
    /// Nothing for a question. The buttons are disabled during a work.
    progress: Option<Progress>,
}

pub struct Window {
    pub handle: gtk::Window,
    place: gtk::Fixed,
    picture: gtk::DrawingArea,
    /// When the window showed something else.
    start: Cell<Instant>,
    pub has_animations: bool,
    look: RefCell<Look>,
    shown: RefCell<Option<Shown>>,
    pressed: Cell<Option<usize>>,
    frame: Cell<Option<usize>>,
    motion: RefCell<Motion>,
    /// Whether the frames follow one another.
    is_awake: Cell<bool>,
    pictures: Pictures,
}

impl Window {
    /// The window of this thread, which is still hidden when it is new.
    pub fn open() -> Result<Rc<Self>> {
        if let Some(window) = current() {
            return Ok(window);
        }
        load_fonts();
        gtk::init()?;
        let palette = Palette::of_system();
        if let Some(settings) = gtk::Settings::default() {
            // For the title bar, which belongs to GTK.
            settings.set_gtk_application_prefer_dark_theme(palette.is_dark);
        }
        if let Some(display) = gdk::Display::default() {
            let style = gtk::CssProvider::new();
            style.load_from_data(STYLE);
            let level = gtk::STYLE_PROVIDER_PRIORITY_APPLICATION;
            gtk::style_context_add_provider_for_display(&display, &style, level);
        }
        let (place, picture) = (gtk::Fixed::new(), gtk::DrawingArea::new());
        place.put(&picture, 0.0, 0.0);
        let has_animations = has_animations();
        let window = Rc::new(Self {
            handle: gtk::Window::builder()
                .title("Brume")
                .resizable(false)
                .child(&place)
                .build(),
            place,
            picture,
            start: Cell::new(Instant::now()),
            has_animations,
            look: RefCell::new(Look::new(palette, 2)),
            shown: RefCell::new(None),
            pressed: Cell::new(None),
            frame: Cell::default(),
            motion: RefCell::new(Motion::new(has_animations)),
            is_awake: Cell::default(),
            pictures: Pictures::default(),
        });
        let known = Rc::downgrade(&window);
        window.picture.set_draw_func(move |_, context, _, _| {
            if let Some(window) = known.upgrade() {
                let _ = window.paint(context);
            }
        });
        events::listen(&window);
        WINDOW.with(|slot| slot.replace(Some(window.clone())));
        Ok(window)
    }

    /// Shows the dialog and waits for the answer. The window stays when the answer is not the last button:
    /// something comes next.
    pub fn ask(&self, dialog: &Dialog) -> Result<Answer> {
        self.show(dialog, None)?;
        self.pressed.set(None);
        let button = loop {
            if let Some(button) = self.pressed.get() {
                break button;
            }
            events::wait(Duration::from_secs(1));
        };
        let (choice, is_checked) = self.choices();
        if button + 1 >= dialog.buttons.len() {
            self.handle.set_visible(false);
        } else {
            self.enable(false);
        }
        Ok(Answer {
            button,
            choice,
            is_checked,
        })
    }

    /// Replaces the content of the window.
    pub fn show(&self, dialog: &Dialog, progress: Option<Progress>) -> Result<()> {
        // The window does not become smaller, so that its buttons stay in place.
        let mut smallest = 0;
        let mut is_new_page = true;
        if let Some(old) = self.shown.take() {
            if self.handle.is_visible() {
                smallest = old.page.height / self.look.borrow().cell;
            }
            // Only the text goes from one step of a work to the next.
            is_new_page = old.dialog.title != dialog.title;
            for (_, control) in old.controls {
                self.place.remove(&control);
            }
        }
        let scale = self.handle.scale_factor().max(1);
        let room = page::fit(dots_per_inch() * scale, room(scale));
        if self.look.borrow().cell != room.cell {
            let palette = self.look.borrow().palette;
            self.look.replace(Look::new(palette, room.cell));
        }
        let look = self.look.borrow();
        // Every place is on a whole point of GTK.
        let measure = |font, text: &str, width| {
            let (width, height) = measure(look.font(font), text, width);
            let whole = |length: i32| (length + 2 * scale - 1) / (2 * scale) * 2 * scale;
            (whole(width), whole(height))
        };
        let page = Page::new(dialog, room, smallest, progress.is_some(), &measure);
        let is_dark = look.palette.is_dark;
        drop(look);
        self.pictures.prepare(dialog.view, is_dark, page.picture);
        let controls: Vec<_> = (page.controls.iter())
            .map(|&(part, area)| {
                let control = controls::create(dialog, part, area, scale);
                let point = |pixels| f64::from(pixels / scale);
                self.place.put(&control, point(area.x), point(area.y));
                (part, control)
            })
            .collect();
        group(&controls);
        for (part, control) in &controls {
            if let (Part::Button(index), Some(button)) = (*part, control.downcast_ref()) {
                self.when_pressed(button, index);
            }
        }
        let size = (page.width / scale, page.height / scale);
        self.picture.set_size_request(size.0, size.1);
        self.place.set_size_request(size.0, size.1);
        // For the screen readers and the bar of the desktop.
        self.handle.set_title(Some(&dialog.title));
        (self.motion.borrow_mut()).change(is_new_page, page.scene_height);
        let focused = Part::Button(dialog.focused);
        self.shown.replace(Some(Shown {
            dialog: dialog.clone(),
            page,
            controls,
            progress,
        }));
        self.start.set(Instant::now());
        self.enable(progress.is_none());
        self.animate();
        self.picture.queue_draw();
        self.wake();
        self.handle.present();
        self.give_focus(focused);
        Ok(())
    }

    fn when_pressed(&self, button: &gtk::Button, index: usize) {
        button.connect_clicked(move |_| {
            if let Some(window) = current() {
                window.press(Some(index));
            }
        });
    }

    pub fn give_focus(&self, wanted: Part) {
        if let Some(control) = self.control(wanted) {
            control.grab_focus();
        }
    }

    fn control(&self, wanted: Part) -> Option<gtk::Widget> {
        let shown = self.shown.borrow();
        let mut controls = shown.iter().flat_map(|shown| &shown.controls);
        controls.find_map(|(part, control)| (*part == wanted).then(|| control.clone()))
    }

    pub fn focused(&self) -> Option<Part> {
        let shown = self.shown.borrow();
        let mut controls = shown.iter().flat_map(|shown| &shown.controls);
        controls.find_map(|(part, control)| control.has_focus().then_some(*part))
    }

    pub fn chosen(&self) -> Part {
        Part::Choice(self.choices().0)
    }

    /// The number of the chosen choice, and whether the box is ticked.
    fn choices(&self) -> (usize, bool) {
        let shown = self.shown.borrow();
        let mut chosen = (0, false);
        for (part, control) in shown.iter().flat_map(|shown| &shown.controls) {
            match part {
                Part::Choice(index) if controls::is_checked(control) => chosen.0 = *index,
                Part::CheckBox => chosen.1 = controls::is_checked(control),
                _ => {}
            }
        }
        chosen
    }

    /// Chooses the one that is `step` places after this one, in a circle, and gives it the keyboard.
    pub fn choose_next(&self, index: usize, step: isize) {
        let next = self.shown.borrow().as_ref().map(|shown| {
            let count = shown.dialog.choices.len() as isize;
            Part::Choice((index as isize + step).rem_euclid(count) as usize)
        });
        if let Some(next) = next
            && let Some(control) = self.control(next)
        {
            controls::check(&control);
            control.grab_focus();
        }
    }

    /// While the work is done, nothing can be pressed.
    fn enable(&self, is_enabled: bool) {
        for (_, control) in self.shown.borrow().iter().flat_map(|shown| &shown.controls) {
            control.set_sensitive(is_enabled);
        }
    }

    /// Answers with this button, or with the last one. Nothing answers for a work that is not finished.
    pub fn press(&self, button: Option<usize>) {
        if let Some(shown) = self.shown.borrow().as_ref()
            && shown.progress.is_none()
        {
            let last = shown.dialog.buttons.len().saturating_sub(1);
            self.pressed.set(Some(button.unwrap_or(last)));
        }
    }

    /// Shows the same dialog on a screen with another scale.
    pub fn show_again(&self) {
        let (choice, is_checked) = self.choices();
        let focused = self.focused();
        let shown =
            (self.shown.borrow().as_ref()).map(|shown| (shown.dialog.clone(), shown.progress));
        let Some((mut dialog, progress)) = shown else {
            return;
        };
        dialog.chosen = choice;
        if let Some(check_box) = &mut dialog.check_box {
            check_box.1 = is_checked;
        }
        if self.show(&dialog, progress).is_ok() {
            self.give_focus(focused.unwrap_or(Part::Button(0)));
        }
    }

    fn paint(&self, context: &cairo::Context) -> std::result::Result<(), cairo::Error> {
        let shown = self.shown.borrow();
        let Some(Shown {
            dialog,
            page,
            progress,
            ..
        }) = shown.as_ref()
        else {
            return Ok(());
        };
        let (look, motion) = (self.look.borrow(), self.motion.borrow());
        let mut canvas = Canvas::new(page.width, page.height);
        let filled = progress.map(|progress| progress.filled(self.has_animations));
        let moment = paint::moment(self.start.get(), self.has_animations);
        let scene = Scene {
            frame: dialog.mood.frame(moment),
            shore: motion.shore(),
            hills: motion.hills(look.cell),
            card: motion.presence(Part::Fact(0)),
        };
        let draw_behind = |canvas: &mut Canvas| {
            let page = (dialog.view, page);
            cards::draw_rising(canvas, &look, page, &self.pictures, &motion);
        };
        paint::window(
            &mut canvas,
            &look,
            dialog,
            page,
            &scene,
            filled,
            draw_behind,
        );
        canvas.show(context, self.handle.scale_factor().max(1))
    }

    /// Draws a control in its own place. Without a button, it is a text.
    pub fn draw_part(
        &self,
        context: &cairo::Context,
        part: Part,
        area: Area,
        button: Option<&gtk::Button>,
    ) -> std::result::Result<(), cairo::Error> {
        let shown = self.shown.borrow();
        let Some(Shown { dialog, page, .. }) = shown.as_ref() else {
            return Ok(());
        };
        let (look, mut motion) = (self.look.borrow(), self.motion.borrow_mut());
        let mut canvas = Canvas::new(area.width, area.height);
        let (all, page) = (Area { x: 0, y: 0, ..area }, (dialog, page));
        if let Some(button) = button {
            let (mut state, wanted) = controls::state(button);
            [state.light, state.checked] = motion.light(part, wanted);
            cards::draw_control(&mut canvas, &look, page, &self.pictures, part, all, state);
        } else {
            paint::text(&mut canvas, &look, page, part, all);
        }
        canvas.fade(look.palette.surface, motion.presence(part));
        if motion.is_changing(part) {
            self.wake();
        }
        canvas.show(context, self.handle.scale_factor().max(1))
    }

    /// Asks for the frames again, after the window went to rest.
    fn wake(&self) {
        if self.has_animations && !self.is_awake.replace(true) {
            self.handle.add_tick_callback(|_, _| match current() {
                Some(window) if window.animate() => ControlFlow::Continue,
                Some(window) => {
                    window.is_awake.set(false);
                    ControlFlow::Break
                }
                None => ControlFlow::Break,
            });
        }
    }

    /// Goes to the next frame, and asks for what has changed to be drawn again. Tells whether something still moves.
    fn animate(&self) -> bool {
        let shown = self.shown.borrow();
        let Some(Shown {
            dialog,
            page,
            controls,
            progress,
        }) = shown.as_ref()
        else {
            return false;
        };
        let moment = paint::moment(self.start.get(), self.has_animations);
        let filled = progress.map_or(0.0, |progress| progress.filled(self.has_animations));
        let mut motion = self.motion.borrow_mut();
        let has_moved = motion.advance(&Goal::new(dialog, page, filled, self.start.get()));
        let frame = Some(dialog.mood.frame(moment));
        let is_drawn = self.frame.replace(frame) == frame
            && !has_moved
            && page.bar.is_none()
            && !motion.is_changing(Part::Fact(0));
        if !is_drawn {
            self.picture.queue_draw();
        }
        let mut is_moving = has_moved || progress.is_some() || moment.is_some();
        for (part, control) in controls {
            if motion.is_changing(*part) {
                is_moving = true;
                controls::draw_again(control);
            }
        }
        is_moving
    }
}

/// The window of this thread.
pub fn current() -> Option<Rc<Window>> {
    WINDOW.with(|window| window.borrow().clone())
}

/// Only one of the choices can be on. The Tab key goes to that one, and the arrows from one to the other.
fn group(controls: &[(Part, gtk::Widget)]) {
    let mut first: Option<&gtk::ToggleButton> = None;
    for (part, control) in controls {
        if let (Part::Choice(_), Some(control)) = (part, control.downcast_ref()) {
            match first {
                None => first = Some(control),
                Some(first) => control.set_group(Some(first)),
            }
        }
    }
}

/// 96, unless the user has made the texts larger.
fn dots_per_inch() -> i32 {
    let wanted = gtk::Settings::default().map_or(-1, |settings| settings.gtk_xft_dpi());
    if wanted <= 0 { 96 } else { wanted / 1024 }
}

/// Pixels of the smallest screen that are free for the window: nobody knows where it will be.
fn room(scale: i32) -> (i32, i32) {
    let monitors = gdk::Display::default().map(|display| display.monitors());
    let sizes = monitors.iter().flat_map(|monitors| {
        let monitors = monitors.iter::<gdk::Monitor>().flatten();
        monitors.map(|monitor| (monitor.geometry().width(), monitor.geometry().height()))
    });
    let (width, height) = sizes
        .reduce(|one, other| (one.0.min(other.0), one.1.min(other.1)))
        .unwrap_or((1280, 720));
    (width * scale, (height - AROUND) * scale)
}
