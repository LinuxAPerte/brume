//! Keys that a page would otherwise receive.

use std::rc::Rc;

use gtk::{gdk, glib, prelude::*};
use webkit::prelude::*;

use crate::engine::{Key, KeyPress, ViewClient, ViewEvent};

/// Hears the shortcuts of the browser while `widget` has the keyboard. A window hears them while nothing on the screen can: a view
/// that is still hidden can have the keyboard, and receives nothing. The letters are heard there too.
pub fn listen_to_keys(widget: &impl IsA<gtk::Widget>, client: &Rc<dyn ViewClient>) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let c = client.clone();
    keys.connect_key_pressed(move |keys, key, code, held| {
        let window = keys.widget().and_downcast::<gtk::Window>();
        if window
            .as_ref()
            .is_some_and(|window| GtkWindowExt::focus(window).is_some_and(|it| it.is_mapped()))
        {
            return glib::Propagation::Proceed;
        }
        let press = KeyPress {
            key: read(key, code),
            control: held.contains(gdk::ModifierType::CONTROL_MASK),
            shift: held.contains(gdk::ModifierType::SHIFT_MASK),
            alt: held.contains(gdk::ModifierType::ALT_MASK),
        };
        if c.shortcut(press) {
            return glib::Propagation::Stop;
        }
        if is_modifier(key) {
            return glib::Propagation::Proceed;
        }
        if c.is_leaving() {
            return glib::Propagation::Stop;
        }
        let is_written = window.is_some() && !press.control && !press.alt;
        let letter = key.to_unicode().filter(|it| is_written && !it.is_control());
        if letter.is_some_and(|letter| c.typed(letter)) {
            return glib::Propagation::Stop;
        }
        c.receives();
        glib::Propagation::Proceed
    });
    widget.add_controller(keys);
}

/// The page also learns a key when it is released, and the middle button pastes.
fn withhold(web: &webkit::WebView, client: &Rc<dyn ViewClient>) {
    let all = gtk::EventControllerLegacy::new();
    all.set_propagation_phase(gtk::PropagationPhase::Capture);
    let c = client.clone();
    all.connect_event(move |_, event| {
        if event.event_type() == gdk::EventType::DropStart {
            finish(event);
        }
        if let Some(way) = side_button(event) {
            if event.event_type() == gdk::EventType::ButtonPress {
                c.shortcut(way);
            }
            return glib::Propagation::Stop;
        }
        let is_written = match event.event_type() {
            gdk::EventType::KeyRelease => event
                .downcast_ref::<gdk::KeyEvent>()
                .is_some_and(|event| !is_modifier(event.keyval())),
            gdk::EventType::ButtonPress => event
                .downcast_ref::<gdk::ButtonEvent>()
                .is_some_and(|event| event.button() == gdk::BUTTON_MIDDLE),
            _ => false,
        };
        if is_written && c.is_leaving() {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    web.add_controller(all);
}

/// The buttons on the side of the mouse, which the engine does not give to the page, like the keys that go back and forward.
fn side_button(event: &gdk::Event) -> Option<KeyPress> {
    let key = match event.downcast_ref::<gdk::ButtonEvent>()?.button() {
        8 => Key::Left,
        9 => Key::Right,
        _ => return None,
    };
    Some(KeyPress {
        key,
        control: false,
        shift: false,
        alt: true,
    })
}

/// The engine ends a drop with every action that was possible. GDK wants a single one and does nothing: the picture that
/// followed the mouse would stay on the screen, and the page that gave the link would wait.
fn finish(event: &gdk::Event) {
    let event = event.downcast_ref::<gdk::DNDEvent>();
    let Some(drop) = event.and_then(gdk::DNDEvent::drop) else {
        return;
    };
    let possible = drop.actions();
    let actions = [
        gdk::DragAction::LINK,
        gdk::DragAction::COPY,
        gdk::DragAction::MOVE,
    ];
    let chosen = actions.into_iter().find(|it| possible.contains(*it));
    if let Some(chosen) = chosen.filter(|it| *it != possible) {
        glib::idle_add_local_once(move || drop.finish(chosen));
    }
}

pub(super) fn listen(web: &webkit::WebView, client: &Rc<dyn ViewClient>) {
    listen_to_keys(web, client);
    // The middle button pastes.
    let middle = gtk::GestureClick::new();
    middle.set_button(gdk::BUTTON_MIDDLE);
    middle.set_propagation_phase(gtk::PropagationPhase::Capture);
    let c = client.clone();
    middle.connect_pressed(move |_, _, _, _| c.receives());
    web.add_controller(middle);
    withhold(web, client);
    let drop = gtk::DropControllerMotion::new();
    let c = client.clone();
    drop.connect_enter(move |_, _, _| c.receives());
    web.add_controller(drop);
    let c = client.clone();
    web.connect_run_file_chooser(move |_, _| {
        c.receives();
        false
    });
    let focus = gtk::EventControllerFocus::new();
    let c = client.clone();
    focus.connect_enter(move |_| c.event(ViewEvent::Focused));
    web.add_controller(focus);
}

/// An input method can write in the page without any key. The view gives way, to be told after the client.
pub(super) fn listen_to_method(web: &webkit::WebView, client: &Rc<dyn ViewClient>) {
    let Some(method) = web.input_method_context() else {
        return;
    };
    web.set_input_method_context(None::<&webkit::InputMethodContext>);
    let c = client.clone();
    method.connect_preedit_started(move |method| give(method, "preedit-started", &*c));
    let c = client.clone();
    method.connect_preedit_changed(move |method| {
        if c.is_leaving() {
            method.stop_signal_emission_by_name("preedit-changed");
        }
    });
    let c = client.clone();
    method.connect_committed(move |method, _| give(method, "committed", &*c));
    web.set_input_method_context(Some(&method));
}

fn give(method: &webkit::InputMethodContext, signal: &str, client: &dyn ViewClient) {
    if client.is_leaving() {
        // The page would hear it after.
        method.stop_signal_emission_by_name(signal);
    } else {
        client.receives();
    }
}

fn is_modifier(key: gdk::Key) -> bool {
    use gdk::Key as K;
    let is_side = |one, other| key == one || key == other;
    is_side(K::Shift_L, K::Shift_R)
        || is_side(K::Control_L, K::Control_R)
        || is_side(K::Alt_L, K::Alt_R)
        || is_side(K::Super_L, K::Super_R)
        || is_side(K::ISO_Level3_Shift, K::Caps_Lock)
}

fn read(key: gdk::Key, code: u32) -> Key {
    // The row of digits, whatever the keyboard writes with it.
    if let 10..=19 = code {
        return Key::Digit(((code - 9) % 10) as u8);
    }
    match key {
        gdk::Key::KP_0 => Key::Digit(0),
        gdk::Key::Tab | gdk::Key::ISO_Left_Tab | gdk::Key::KP_Tab => Key::Tab,
        gdk::Key::Escape => Key::Escape,
        gdk::Key::Page_Up | gdk::Key::KP_Page_Up => Key::PageUp,
        gdk::Key::Page_Down | gdk::Key::KP_Page_Down => Key::PageDown,
        gdk::Key::Left | gdk::Key::KP_Left => Key::Left,
        gdk::Key::Right | gdk::Key::KP_Right => Key::Right,
        gdk::Key::plus | gdk::Key::equal | gdk::Key::KP_Add => Key::Plus,
        gdk::Key::minus | gdk::Key::KP_Subtract => Key::Minus,
        gdk::Key::comma => Key::Comma,
        gdk::Key::F1 => Key::Function(1),
        gdk::Key::F3 => Key::Function(3),
        gdk::Key::F4 => Key::Function(4),
        gdk::Key::F5 => Key::Function(5),
        gdk::Key::F6 => Key::Function(6),
        gdk::Key::F8 => Key::Function(8),
        gdk::Key::F11 => Key::Function(11),
        gdk::Key::F12 => Key::Function(12),
        _ => match key.to_unicode() {
            Some(letter) if letter.is_ascii_alphabetic() => {
                Key::Letter(letter.to_ascii_uppercase())
            }
            _ => Key::Other,
        },
    }
}
