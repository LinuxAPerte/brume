//! The window of the browser. The interface draws its title bar; the system keeps its shadow and its
//! borders, which resize it.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    path::Path,
    rc::Rc,
    time::Duration,
};

use brume_native::Contrast;
use gtk::{gdk, glib, prelude::*};

use super::{
    host::Layers,
    title_bar::{Press, TitleBar},
};
pub use super::{host::ViewHost, wake::Waker};
use crate::platform::{
    Error, Result,
    field::{TextField, Writer},
    surface::{Client, Surface},
    window::{DragArea, Placement, WindowEvent},
};

const DEFAULT_SIZE: (i32, i32) = (1280, 840);
const MIN_SIZE: (i32, i32) = (480, 360);

/// A picture put over the window: none can be made on Linux yet.
pub enum Cover {}

type Handler = Box<dyn Fn(WindowEvent)>;

thread_local! {
    static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
    static HAS_QUIT: Cell<bool> = const { Cell::new(false) };
}

/// Runs the main loop until `Window::quit`.
pub fn run() {
    let context = glib::MainContext::default();
    while !HAS_QUIT.get() {
        context.iteration(true);
    }
}

pub(super) fn emit(event: WindowEvent) {
    HANDLER.with_borrow(|handler| {
        if let Some(handler) = handler {
            handler(event);
        }
    });
}

pub struct Window {
    window: gtk::Window,
    layers: Layers,
    background: gtk::CssProvider,
    title_bar: TitleBar,
    is_fullscreen: Cell<bool>,
    timers: RefCell<HashMap<usize, glib::SourceId>>,
}

impl Window {
    /// Creates the window without showing it. `handler` receives every event on this thread. GTK already
    /// counts in logical pixels, so `scale` has nothing to replace.
    pub fn create(
        placement: Option<Placement>,
        _scale: Option<f64>,
        handler: impl Fn(WindowEvent) + 'static,
    ) -> Result<Self> {
        gtk::init().map_err(|error| Error::new(error.to_string()))?;
        HANDLER.set(Some(Box::new(handler)));
        let back = gtk::DrawingArea::new();
        back.connect_resize(|_, _, _| emit(WindowEvent::Resized));
        let layers = Layers::new(&back);
        // The place of a window cannot be chosen under Wayland: only its size is used again.
        let (width, height) = placement.map_or(DEFAULT_SIZE, |place| (place.width, place.height));
        let window = gtk::Window::builder()
            .title("Brume")
            .child(layers.widget())
            .default_width(width.max(MIN_SIZE.0))
            .default_height(height.max(MIN_SIZE.1))
            .width_request(MIN_SIZE.0)
            .height_request(MIN_SIZE.1)
            .build();
        // An empty title bar replaces the one of the system, and keeps the borders.
        let title_bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        title_bar.set_visible(false);
        window.set_titlebar(Some(&title_bar));
        window.connect_close_request(|_| {
            emit(WindowEvent::CloseRequested);
            glib::Propagation::Stop
        });
        window.connect_is_active_notify(|window| {
            emit(WindowEvent::FocusChanged(window.is_active()));
        });
        window.connect_realize(|window| {
            if let Some(toplevel) = toplevel(window) {
                toplevel.connect_state_notify(|_| emit(WindowEvent::Resized));
            }
        });
        let background = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(
            &WidgetExt::display(&window),
            &background,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        super::caret::rest_in(&window);
        super::shell::when_look_changes(|| emit(WindowEvent::ThemeChanged));
        Ok(Self {
            window,
            layers,
            background,
            title_bar: TitleBar::default(),
            is_fullscreen: Cell::new(false),
            timers: RefCell::default(),
        })
    }

    pub(super) fn raw(&self) -> &gtk::Window {
        &self.window
    }

    pub fn waker(&self) -> Waker {
        Waker::new()
    }

    /// GTK converts the logical pixels itself.
    pub fn scale(&self) -> f64 {
        1.0
    }

    pub fn show(&self, maximized: bool) {
        if maximized {
            self.window.maximize();
        }
        self.window.present();
    }

    pub fn hide(&self) {
        self.window.set_visible(false);
    }

    /// Brings the window to the front after another start of the browser.
    pub fn activate(&self) {
        self.window.present();
    }

    pub fn is_maximized(&self) -> bool {
        self.window.is_maximized()
    }

    pub fn is_minimized(&self) -> bool {
        toplevel(&self.window)
            .is_some_and(|toplevel| toplevel.state().contains(gdk::ToplevelState::MINIMIZED))
    }

    pub fn minimize(&self) {
        self.window.minimize();
    }

    pub fn toggle_maximized(&self) {
        if self.is_maximized() {
            self.window.unmaximize();
        } else {
            self.window.maximize();
        }
    }

    pub fn request_close(&self) {
        super::wake::on_main_thread(|| emit(WindowEvent::CloseRequested));
    }

    /// Hands the mouse button being held to the system, to move or resize the window.
    pub fn start_drag(&self, area: DragArea) {
        if let Some(toplevel) = toplevel(&self.window)
            && self.title_bar.press(&toplevel, area) == Press::Double
        {
            self.toggle_maximized();
        }
    }

    /// The system only opens this menu for a click that it has seen itself, not for one in a web view.
    pub fn show_system_menu(&self) {}

    /// The colours of the contrast theme of the system. The bars keep those of Brume here.
    pub const fn contrast(&self) -> Option<Contrast> {
        None
    }

    /// Neither X11 nor Wayland lets a window stay out of what the other programs record.
    pub fn set_captured(&self, is_captured: bool) -> Result<()> {
        if is_captured {
            return Ok(());
        }
        Err(Error::new("a window cannot be hidden from recordings"))
    }

    /// Only useful while the engine cannot draw, which never happens on purpose here.
    pub fn cover(&self) -> Result<Cover> {
        Err(Error::new("the window has no picture of itself"))
    }

    pub fn set_fullscreen(&self, fullscreen: bool) {
        if self.is_fullscreen.replace(fullscreen) == fullscreen {
            return;
        }
        if fullscreen {
            self.window.fullscreen();
        } else {
            self.window.unfullscreen();
        }
    }

    /// Size to store for the next start: the normal one, even when maximized or full screen.
    pub fn placement(&self) -> Option<Placement> {
        let (width, height) = self.window.default_size();
        Some(Placement {
            x: 0,
            y: 0,
            width,
            height,
            maximized: self.is_maximized(),
        })
    }

    pub fn set_title(&self, title: &str) {
        self.window.set_title(Some(title));
    }

    /// Colour shown before the interface is painted.
    pub fn set_background(&self, (r, g, b): (u8, u8, u8), dark: bool) {
        // Without a compositor, GTK draws a border in the place of the shadow, and leaves it around the whole screen.
        self.background.load_from_data(&format!(
            "window {{ background: rgb({r}, {g}, {b}); border-radius: 0; }}
             window.solid-csd.maximized, window.solid-csd.fullscreen {{ padding: 0; border: none; }}"
        ));
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_application_prefer_dark_theme(dark);
        }
    }

    /// The timer rings again and again, until it is stopped.
    pub fn set_timer(&self, id: usize, milliseconds: u32) {
        let delay = Duration::from_millis(milliseconds.into());
        let timer = glib::timeout_add_local(delay, move || {
            emit(WindowEvent::Timer(id));
            glib::ControlFlow::Continue
        });
        if let Some(old) = self.timers.borrow_mut().insert(id, timer) {
            old.remove();
        }
    }

    pub fn stop_timer(&self, id: usize) {
        if let Some(timer) = self.timers.borrow_mut().remove(&id) {
            timer.remove();
        }
    }

    pub fn client_size(&self) -> (i32, i32) {
        let views = self.layers.widget();
        match (views.width(), views.height()) {
            // Not drawn yet.
            (0, _) | (_, 0) => self.window.default_size(),
            size => size,
        }
    }

    pub fn create_view_host(&self, _see_through: bool) -> Result<ViewHost> {
        Ok(self.layers.add())
    }

    /// A place that Brume draws itself, above what was created before.
    pub fn create_surface(&self, client: Rc<dyn Client>) -> Result<Surface> {
        Ok(Surface::new(self.layers.add(), client))
    }

    /// The same, above the page. Here the page is a widget like the others.
    pub fn create_panel(&self, client: Rc<dyn Client>) -> Result<Surface> {
        self.create_surface(client)
    }

    /// A line where the user writes, which is hidden at first. `folder` belongs to the program.
    pub fn create_field(&self, folder: &Path, writer: Rc<dyn Writer>) -> Result<TextField> {
        Ok(TextField::new(self.layers.add(), folder, writer))
    }

    /// Pixels of the screen for one of `client_size`.
    pub fn density(&self) -> f64 {
        f64::from(self.window.scale_factor())
    }

    pub fn widget(&self) -> &gtk::Window {
        &self.window
    }

    pub fn focus(&self) {
        gtk::prelude::GtkWindowExt::set_focus(&self.window, None::<&gtk::Widget>);
    }

    /// Nothing in the window has the keyboard.
    pub fn has_keyboard(&self) -> bool {
        gtk::prelude::GtkWindowExt::focus(&self.window).is_none()
    }

    pub fn quit(&self) {
        HAS_QUIT.set(true);
        glib::MainContext::default().wakeup();
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        for (_, timer) in self.timers.borrow_mut().drain() {
            timer.remove();
        }
        self.window.destroy();
    }
}

fn toplevel(window: &gtk::Window) -> Option<gdk::Toplevel> {
    window.surface().and_downcast()
}
