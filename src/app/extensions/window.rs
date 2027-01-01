//! The small window of an extension: a view of its own, above a card that the interface draws.

use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use url::Url;

use super::{App, READING_TIMER};
use crate::{
    app::{
        outside::is_outside,
        policy::{Client, Source},
        tab::TabId,
    },
    engine::{
        ViewEvent,
        requests::NewWindowRequest,
        view::{Bounds, Corners, Role, View},
    },
    extensions::adapt::PRESS,
    platform,
};

/// What the engine of the stores accepts, in the units of the page.
const SMALLEST: f64 = 25.0;
const LARGEST: (f64, f64) = (800.0, 600.0);
/// Time given to an extension to open its first page once it was added.
const WELCOME: Duration = Duration::from_secs(10);
/// What it opens this long after its small window was closed is still what the user pressed there.
const PRESSED: Duration = Duration::from_secs(10);
/// The engine first reads the lists of an extension, and blocks its pages meanwhile: those of a blocker take some seconds.
const READING: Duration = Duration::from_secs(20);
const NEXT_TRY: u32 = 400;

pub struct ExtensionWindow {
    id: String,
    view: Option<View>,
    /// The one that extensions give to this view.
    pub number: Option<i64>,
    /// Asked by its page, once it is there.
    size: Option<(f64, f64)>,
    /// Given by the interface, which draws the card.
    place: Option<Place>,
    /// Its page only presses the button of the extension: nothing of it is shown.
    is_pressing: bool,
    /// The engine shows its own page in place of the one of the extension.
    is_blocked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
pub struct Place {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}

impl ExtensionWindow {
    pub fn state(&self) -> Value {
        let size = self
            .size
            .map(|(width, height)| json!({ "width": width, "height": height }));
        json!({ "id": self.id, "size": size })
    }

    pub fn view(&self) -> Option<&View> {
        self.view.as_ref().filter(|_| self.place.is_some())
    }
}

impl App {
    /// The small window has to know which tab is behind it.
    pub(super) fn ask_for_extension(&mut self, id: String) {
        // An extension never sees a bubble.
        let is_bubble = self.tabs.active().is_some_and(|tab| tab.bubble.is_some());
        if cfg!(not(windows)) && is_bubble {
            return self.toast("extension-bubble");
        }
        let is_known =
            (self.tabs.active()).is_none_or(|tab| tab.view.is_none() || tab.extension_id.is_some());
        if is_known || self.blocker.can_ask() != Some(true) {
            return self.open_extension(id);
        }
        self.extensions.wanted = Some(id);
        self.blocker.look_for_tabs();
    }

    /// The tabs have their numbers.
    pub(in crate::app) fn open_wanted_extension(&mut self) {
        if let Some(id) = self.extensions.wanted.take() {
            self.open_extension(id);
        }
    }

    fn open_extension(&mut self, id: String) {
        let is_open = self
            .extensions
            .window
            .as_ref()
            .is_some_and(|window| window.id == id);
        self.close_extension();
        let Some(address) = self.extensions.known.popup(&id).filter(|_| !is_open) else {
            return;
        };
        let Some(environment) = self.engine.environment() else {
            return;
        };
        let is_pressing = address.ends_with(PRESS);
        let client = Rc::new(Client {
            source: Source::Extension(id.clone()),
            policy: self.policy.clone(),
            queue: self.queue.clone(),
            wire: None,
        });
        let queue = self.queue.clone();
        let wanted = id.clone();
        let behind = self.tabs.active().and_then(|tab| tab.extension_id);
        let created = move |view: platform::Result<View>| {
            queue.then(move |app| {
                let window = app.extensions.window.as_mut();
                let window = window.filter(|window| window.id == wanted && window.view.is_none());
                if let (Some(window), Ok(view)) = (window, view) {
                    let scale = app.window.scale();
                    view.set_bounds(Bounds {
                        width: (LARGEST.0 * scale) as i32,
                        height: (LARGEST.1 * scale) as i32,
                        ..Bounds::default()
                    });
                    let _ = view.open_popup(&address, behind);
                    window.view = Some(view);
                }
            });
        };
        let started = self.window.create_view_host(false).and_then(|host| {
            View::create(
                environment,
                host,
                Role::Extension,
                self.options.scale,
                client,
                created,
            )
        });
        if started.is_ok() {
            self.extensions.window = Some(ExtensionWindow {
                id,
                view: None,
                number: None,
                size: None,
                place: None,
                is_pressing,
                is_blocked: false,
            });
            if !is_pressing {
                self.open_panel("extension");
            }
        }
    }

    pub(in crate::app) fn open_extension_again(&mut self) {
        self.window.stop_timer(READING_TIMER);
        let behind = self.tabs.active().and_then(|tab| tab.extension_id);
        if let Some(window) = &self.extensions.window
            && let Some(view) = &window.view
            && let Some(address) = self.extensions.known.popup(&window.id)
        {
            let _ = view.open_popup(&address, behind);
        }
    }

    pub(in crate::app) fn close_extension(&mut self) {
        if self.extensions.window.take().is_some() {
            self.extensions.pressed = Some(Instant::now());
            self.focus_view();
        }
    }

    pub(in crate::app) fn extension_event(&mut self, id: &str, event: ViewEvent) {
        let is_ready = self.extensions.answers.contains_key(id)
            && (self.extensions.loaded).is_none_or(|it| it.elapsed() > READING);
        let window = self.extensions.window.as_mut();
        let Some(window) = window.filter(|window| window.id == id) else {
            return;
        };
        match event {
            // The extension chose its small window while it was running.
            ViewEvent::NavigationStarted(navigation)
                if window.is_pressing
                    && navigation.url != "about:blank"
                    && !navigation.url.ends_with(PRESS) =>
            {
                window.is_pressing = false;
                self.open_panel("extension");
            }
            ViewEvent::ContentLoading { is_error, .. } => window.is_blocked = is_error,
            ViewEvent::NavigationCompleted { .. } if window.is_blocked && !is_ready => {
                self.window.set_timer(READING_TIMER, NEXT_TRY);
            }
            ViewEvent::NavigationCompleted { .. } if !window.is_pressing => {
                self.measure_extension();
            }
            // No tab asked for it.
            ViewEvent::Download(request) => self.start_download(TabId::MAX, request),
            ViewEvent::FileCheck(check) => self.check_file(check),
            ViewEvent::NewWindow(request) => self.extension_opens(request),
            ViewEvent::CloseRequested | ViewEvent::Failed(_) => self.close_extension(),
            _ => {}
        }
    }

    /// The page that an extension opens comes to the last view that was used, as if its page had asked for it.
    pub(in crate::app) fn is_from_an_extension(&mut self, request: &NewWindowRequest) -> bool {
        let is_recent = |moment: Option<Instant>| moment.is_some_and(|it| it.elapsed() < WELCOME);
        // The engine always says that the user wanted the tab of an extension: without a click, a site asks for this one.
        if !request.user_initiated {
            return false;
        }
        if self.extensions.window.is_some() {
            return true;
        }
        if request.url.starts_with("chrome-extension://") {
            return is_recent(self.extensions.loaded);
        }
        // The first page of an extension that was just added can be on its site.
        is_recent(self.extensions.added.take())
    }

    /// In front when the user pressed something in the small window, otherwise behind what they look at.
    pub(in crate::app) fn extension_opens(&mut self, mut request: NewWindowRequest) {
        let is_recent = (self.extensions.pressed).is_some_and(|moment| moment.elapsed() < PRESSED);
        let window = self.extensions.window.as_mut();
        // The page that saves a file is not to be looked at.
        let is_wanted = (window.is_some() || is_recent) && !request.url.contains(PRESS);
        if let Some(view) = window.and_then(|window| window.view.take()) {
            request.close_after(view);
        }
        self.close_extension();
        if let Some(active) = self.tabs.active_id() {
            self.open_window(active, request, !is_wanted);
        }
    }

    /// A link of the small window opens in a tab, as from a page.
    pub(in crate::app) fn leave_extension(&mut self, address: &str) {
        if let Ok(url) = Url::parse(address)
            && !is_outside(&url)
        {
            self.go(&url, true, false);
        }
        self.close_extension();
    }

    /// The first answer comes at once, the next ones when the page changes its size.
    fn measure_extension(&mut self) {
        let Some(window) = &self.extensions.window else {
            return;
        };
        let Some(view) = &window.view else {
            return;
        };
        let (queue, id) = (self.queue.clone(), window.id.clone());
        view.measure(window.size, move |(width, height), number| {
            queue.then(move |app| {
                let window = app.extensions.window.as_mut();
                if let Some(window) = window.filter(|window| window.id == id) {
                    window.number = number.or(window.number);
                    let within = |length: f64, largest: f64| length.clamp(SMALLEST, largest);
                    window.size = Some((within(width, LARGEST.0), within(height, LARGEST.1)));
                }
            });
        });
    }

    /// The interface has drawn the card, or closed it.
    pub(in crate::app) fn place_extension(&mut self, place: Option<Place>) {
        let Some(place) = place else {
            return self.close_extension();
        };
        let scale = self.window.scale();
        let Some(window) = &mut self.extensions.window else {
            return;
        };
        let is_first = window.place.replace(place).is_none();
        let Some(view) = &window.view else {
            return;
        };
        let physical = |length: f64| (length * scale).round() as i32;
        view.set_bounds(Bounds {
            x: physical(place.left),
            y: physical(place.top),
            width: physical(place.width),
            height: physical(place.height),
            corners: Corners::Whole,
        });
        view.set_visible(true);
        view.raise();
        if is_first {
            view.focus();
        }
        self.measure_extension();
    }
}
