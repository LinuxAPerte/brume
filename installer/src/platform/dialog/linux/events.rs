//! What the window does when something happens in it.

use std::{cell::Cell, rc::Rc, time::Duration};

use gtk::{gdk, glib, prelude::*};

use super::{page::Part, window::Window};

pub fn listen(window: &Rc<Window>) {
    let known = Rc::downgrade(window);
    window.handle.connect_close_request(move |_| {
        if let Some(window) = known.upgrade() {
            window.press(None);
        }
        // Whoever asked the question closes the window.
        glib::Propagation::Stop
    });

    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    // A key that stays down does not answer to the next question.
    let held = Rc::new(Cell::new(None));
    let released = held.clone();
    keys.connect_key_released(move |_, _, code, _| {
        if released.get() == Some(code) {
            released.set(None);
        }
    });
    let known = Rc::downgrade(window);
    keys.connect_key_pressed(move |_, key, code, _| {
        let Some(window) = known.upgrade() else {
            return glib::Propagation::Proceed;
        };
        match (key, window.focused()) {
            (gdk::Key::Left, Some(Part::Choice(index))) => window.choose_next(index, -1),
            (gdk::Key::Right, Some(Part::Choice(index))) => window.choose_next(index, 1),
            (gdk::Key::Down, Some(Part::Choice(_))) => window.give_focus(Part::Button(0)),
            (gdk::Key::Up, Some(Part::Button(_))) => window.give_focus(window.chosen()),
            (gdk::Key::Escape | gdk::Key::Return | gdk::Key::KP_Enter, _) => {
                // The one that stays down since the question before does not count.
                if held.replace(Some(code)) != Some(code) {
                    match window.focused() {
                        _ if key == gdk::Key::Escape => window.press(None),
                        Some(Part::Button(index)) => window.press(Some(index)),
                        _ => window.press(Some(0)),
                    }
                }
            }
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    window.handle.add_controller(keys);

    let known = Rc::downgrade(window);
    window.handle.connect_scale_factor_notify(move |_| {
        if let Some(window) = known.upgrade() {
            window.show_again();
        }
    });
}

/// Waits for something to happen in the window, during this time at most, and answers to it.
pub fn wait(time: Duration) {
    let is_over = Rc::new(Cell::new(false));
    let over = is_over.clone();
    let timer = glib::timeout_add_local_once(time, move || over.set(true));
    glib::MainContext::default().iteration(true);
    if !is_over.get() {
        timer.remove();
    }
}
