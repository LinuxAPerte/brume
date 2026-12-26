//! The window. It stays open from the first question to the last message, and its content changes.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use gtk::{cairo, gdk, prelude::*};

use super::{
    Answer, Dialog, Result,
    canvas::{Canvas, WRAPPED, measure},
    colors::{Font, Palette},
    controls::{self, STYLE},
    events,
    look::{Look, has_animations, load_fonts},
    page::{self, Page, Part},
    paint,
    progress::Progress,
};

/// Points taken by the bars of the desktop and by the title, which nobody tells.
const AROUND: i32 = 100;

thread_local! {
    static WINDOW: RefCell<Option<Rc<Window>>> = const { RefCell::new(None) };
}

struct Shown {
    dialog: Rc<Dialog>,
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
    look: RefCell<Rc<Look>>,
    shown: RefCell<Option<Shown>>,
    pressed: Cell<Option<usize>>,
    frame: Cell<Option<usize>>,
}

impl Window {
    /// The window of this thread, which is still hidden when it is new.
    pub fn open() -> Result<Rc<Self>> {
        if let Some(window) = WINDOW.with(|window| window.borrow().clone()) {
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
        let window = Rc::new(Self {
            handle: gtk::Window::builder()
                .title("Brume")
                .resizable(false)
                .child(&place)
                .build(),
            place,
            picture,
            start: Cell::new(Instant::now()),
            has_animations: has_animations(),
            look: RefCell::new(Rc::new(Look::new(palette, 2))),
            shown: RefCell::new(None),
            pressed: Cell::new(None),
            frame: Cell::default(),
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
        if let Some(old) = self.shown.take() {
            if self.handle.is_visible() {
                smallest = old.page.height / self.look.borrow().cell;
            }
            for (_, control) in old.controls {
                self.place.remove(&control);
            }
        }
        let scale = self.handle.scale_factor().max(1);
        let (cell, scene) = page::fit(dots_per_inch() * scale, room(scale));
        if self.look.borrow().cell != cell {
            let palette = self.look.borrow().palette;
            self.look.replace(Rc::new(Look::new(palette, cell)));
        }
        let look = self.look.borrow().clone();
        // Every place is on a whole point of GTK.
        let measure = |font, text: &str, width| {
            let (width, height) = measure(look.font(font), text, width);
            let whole = |length: i32| (length + 2 * scale - 1) / (2 * scale) * 2 * scale;
            (whole(width), whole(height))
        };
        let heights = (scene, smallest);
        let page = Page::new(dialog, cell, heights, progress.is_some(), &measure);
        let dialog = Rc::new(dialog.clone());
        let controls: Vec<_> = (page.controls.iter())
            .map(|&(part, area)| {
                let control = controls::create(&look, &dialog, part, area, scale);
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
        self.shown.replace(Some(Shown {
            dialog,
            page,
            controls,
            progress,
        }));
        self.start.set(Instant::now());
        self.enable(progress.is_none());
        self.picture.queue_draw();
        self.handle.present();
        self.give_focus(Part::Button(0));
        Ok(())
    }

    fn when_pressed(&self, button: &gtk::Button, index: usize) {
        button.connect_clicked(move |_| {
            if let Some(window) = WINDOW.with(|window| window.borrow().clone()) {
                window.press(Some(index));
            }
        });
    }

    fn give_focus(&self, wanted: Part) {
        let control = self.shown.borrow().as_ref().and_then(|shown| {
            let mut controls = shown.controls.iter();
            controls.find_map(|(part, control)| (*part == wanted).then(|| control.clone()))
        });
        if let Some(control) = control {
            control.grab_focus();
        }
    }

    pub fn focused(&self) -> Option<Part> {
        let shown = self.shown.borrow();
        let mut controls = shown.iter().flat_map(|shown| &shown.controls);
        controls.find_map(|(part, control)| control.has_focus().then_some(*part))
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
        let shown = (self.shown.borrow().as_ref())
            .map(|shown| (Dialog::clone(&shown.dialog), shown.progress));
        let Some((mut dialog, progress)) = shown else {
            return;
        };
        if let Some(check_box) = &mut dialog.check_box {
            check_box.1 = is_checked;
        }
        if self.show(&dialog, progress).is_ok() {
            for (part, control) in self.shown.borrow().iter().flat_map(|shown| &shown.controls) {
                if let (Part::Choice(index), Some(control)) =
                    (part, control.downcast_ref::<gtk::ToggleButton>())
                    && *index == choice
                {
                    control.set_active(true);
                }
            }
            self.give_focus(focused.unwrap_or(Part::Button(0)));
        }
    }

    fn paint(&self, context: &cairo::Context) -> std::result::Result<(), cairo::Error> {
        let shown = self.shown.borrow();
        let Some(shown) = shown.as_ref() else {
            return Ok(());
        };
        let (page, look) = (&shown.page, self.look.borrow().clone());
        let mut canvas = Canvas::new(page.width, page.height);
        let filled = (shown.progress).map(|progress| progress.filled(self.has_animations));
        paint::window(
            &mut canvas,
            &look,
            &shown.dialog,
            page,
            paint::moment(self.start.get(), self.has_animations),
            filled,
        );
        for &(part, area) in &page.controls {
            let dialog = &shown.dialog;
            let (font, ink, text) = match part {
                Part::Title => {
                    let is_large = page.has_large_title;
                    (Font::Title { is_large }, look.palette.ink, &dialog.title)
                }
                Part::Text => (Font::Text, look.palette.ink_soft, &dialog.text),
                Part::Fact(index) => (Font::Text, look.palette.ink, &dialog.facts[index].text),
                Part::Choice(_) | Part::CheckBox | Part::Button(_) => continue,
            };
            canvas.text(look.font(font), ink, area, text, WRAPPED);
        }
        canvas.show(context, self.handle.scale_factor().max(1))
    }

    /// Draws the window again when the stroke has changed, and the bar.
    pub fn animate(&self) {
        let shown = self.shown.borrow();
        let Some(shown) = shown.as_ref() else {
            return;
        };
        let moment = paint::moment(self.start.get(), self.has_animations);
        let frame = Some(shown.dialog.mood.frame(moment));
        if self.frame.replace(frame) != frame || shown.page.bar.is_some() {
            self.picture.queue_draw();
        }
    }
}

/// Only one of the choices can be on. The arrows go from one to the other.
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
