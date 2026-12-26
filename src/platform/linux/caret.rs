//! The caret stops blinking when nobody writes. GTK does it in its own fields, WebKit does not: a field that waits
//! for a word made the window be drawn again twice a second, for as long as it was open.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gtk::{gdk, glib, prelude::*};

/// Time between two changes of the caret at rest, in milliseconds: eleven days.
const NEVER: i32 = 1_000_000_000;
const BLINK: &str = "gtk-cursor-blink-time";

/// Watches the gestures in this window. A user who does not want a caret that blinks keeps this choice.
pub(super) fn rest_in(window: &gtk::Window) {
    let settings = gtk::Settings::for_display(&WidgetExt::display(window));
    let delay = Duration::from_secs(settings.gtk_cursor_blink_timeout().max(1) as u64);
    let timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::default();
    let wake = move || {
        let was_resting = match timer.take() {
            Some(waiting) => {
                waiting.remove();
                false
            }
            None => true,
        };
        if was_resting {
            settings.reset_property(BLINK);
        }
        let (rest, settings) = (timer.clone(), settings.clone());
        let waiting = glib::timeout_add_local_once(delay, move || {
            rest.take();
            settings.set_property(BLINK, NEVER);
        });
        timer.replace(Some(waiting));
    };
    wake();
    let gestures = gtk::EventControllerLegacy::new();
    gestures.set_propagation_phase(gtk::PropagationPhase::Capture);
    gestures.connect_event(move |_, event| {
        use gdk::EventType::{ButtonPress, FocusChange, KeyPress, TouchBegin};
        if matches!(
            event.event_type(),
            ButtonPress | FocusChange | KeyPress | TouchBegin
        ) {
            wake();
        }
        glib::Propagation::Proceed
    });
    window.add_controller(gestures);
}
