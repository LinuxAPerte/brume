//! A line where the user writes, through GTK.
#![allow(unsafe_code)]

use std::{
    cell::{Cell, RefCell},
    ffi::{CString, c_char, c_int, c_void},
    fs,
    os::unix::ffi::OsStrExt,
    path::Path,
    rc::Rc,
};

use brume_native::{FONT, Field, FieldKey, one_line};
use gtk::{gdk, glib, prelude::*};

use super::host::ViewHost;
use crate::platform::field::Writer;

const FAMILY: &str = "Atkinson Hyperlegible Mono";
const CLASS: &str = "brume-field";

pub struct TextField {
    text: gtk::Text,
    host: ViewHost,
    style: gtk::CssProvider,
    shown: RefCell<Option<Field>>,
    /// Brume writes in the field itself.
    is_filling: Rc<Cell<bool>>,
    /// All its text is selected, and the user has done nothing in it yet.
    is_fresh: Rc<Cell<bool>>,
}

impl TextField {
    /// `host` is the place of the field in the window. `folder` holds the font of the program for GTK.
    pub(super) fn new(host: ViewHost, folder: &Path, writer: Rc<dyn Writer>) -> Self {
        give_font(folder);
        let text = gtk::Text::builder()
            .propagate_text_width(false)
            .enable_emoji_completion(false)
            .css_classes([CLASS])
            .build();
        let style = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(
            &WidgetExt::display(&text),
            &style,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        host.hold(&text);
        let is_filling = Rc::new(Cell::new(false));
        let is_fresh = Rc::new(Cell::new(false));
        listen(&text, &is_filling, &writer);
        keep_selected(&text, &is_filling, &is_fresh);
        Self {
            text,
            host,
            style,
            shown: RefCell::default(),
            is_filling,
            is_fresh,
        }
    }

    pub fn widget(&self) -> &gtk::Widget {
        self.text.upcast_ref()
    }

    /// Shows the field, or hides it. A new one has all its text selected, and takes the keyboard.
    pub fn show(&self, field: Option<&Field>) {
        let former = self.shown.replace(field.cloned());
        if former.as_ref() == field {
            return;
        }
        let Some(field) = field else {
            self.host.set_visible(false);
            // It can be a password.
            self.is_filling.set(true);
            self.text.set_text("");
            return self.is_filling.set(false);
        };
        self.place(field);
        self.text
            .update_property(&[gtk::accessible::Property::Label(&field.name)]);
        if former.is_none_or(|former| former.turn != field.turn) {
            self.is_filling.set(true);
            self.text.set_text(&field.text);
            self.text.set_placeholder_text(Some(&field.hint));
            self.text.set_visibility(!field.is_secret);
            self.text.set_input_purpose(if field.is_secret {
                gtk::InputPurpose::Password
            } else {
                gtk::InputPurpose::FreeForm
            });
            self.host.set_visible(true);
            self.host.raise();
            self.text.grab_focus();
            self.text.select_region(0, -1);
            self.is_filling.set(false);
            self.is_fresh.set(true);
        }
    }

    /// Gives it the keyboard, and leaves the text as it is.
    pub fn focus(&self) {
        self.text.grab_focus_without_selecting();
    }

    /// Writes a letter in place of what is selected, as if it was typed here.
    pub fn insert(&self, letter: char) {
        self.text.delete_selection();
        let mut place = self.text.position();
        self.text.insert_text(&letter.to_string(), &mut place);
        self.text.set_position(place);
    }

    /// The page may have come above the field. GTK moves it with its window.
    pub fn follow(&self) {
        if self.shown.borrow().is_some() {
            self.host.raise();
        }
    }

    fn place(&self, field: &Field) {
        let scale = self.text.scale_factor();
        self.host.set_bounds(
            field.area.left / scale,
            field.area.top / scale,
            field.area.width() / scale,
            field.area.height() / scale,
        );
        {
            let size = field.size / f64::from(scale);
            let (ink, behind) = (field.ink & 0xff_ffff, field.behind & 0xff_ffff);
            let hint = field.hint_ink & 0xff_ffff;
            let weight = field.weight;
            self.style.load_from_data(&format!(
                "text.{CLASS} {{ font-family: \"{FAMILY}\"; font-size: {size}px; font-weight: {weight}; \
                 color: #{ink:06x}; caret-color: #{ink:06x}; background: #{behind:06x}; padding: 0; \
                 border: none; outline: none; box-shadow: none; }}\n\
                 text.{CLASS} placeholder {{ color: #{hint:06x}; opacity: 1; }}"
            ));
        }
    }
}

fn listen(text: &gtk::Text, is_filling: &Rc<Cell<bool>>, writer: &Rc<dyn Writer>) {
    let (w, is_filling) = (writer.clone(), is_filling.clone());
    text.connect_changed(move |text| {
        if is_filling.get() {
            return;
        }
        // GTK keeps the lines of what is pasted, as signs that no address has.
        let written = text.text();
        let kept = one_line(&written);
        if let Some(kept) = &kept {
            is_filling.set(true);
            text.set_text(kept);
            text.set_position(-1);
            is_filling.set(false);
        }
        w.wrote(kept.as_deref().unwrap_or(&written));
    });
    // An input method has its own use of these keys.
    let is_composing = Rc::new(Cell::new(false));
    let composing = is_composing.clone();
    text.connect_preedit_changed(move |_, preedit| composing.set(!preedit.is_empty()));
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let (w, weak) = (writer.clone(), text.downgrade());
    keys.connect_key_pressed(move |_, key, _, held| {
        let Some(text) = weak.upgrade().filter(|_| !is_composing.get()) else {
            return glib::Propagation::Proceed;
        };
        let key = match key {
            gdk::Key::Up | gdk::Key::KP_Up => FieldKey::Up,
            gdk::Key::Down | gdk::Key::KP_Down => FieldKey::Down,
            gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::ISO_Enter => FieldKey::Enter {
                control: held.contains(gdk::ModifierType::CONTROL_MASK),
                alt: held.contains(gdk::ModifierType::ALT_MASK),
                shift: held.contains(gdk::ModifierType::SHIFT_MASK),
            },
            gdk::Key::Escape => FieldKey::Escape,
            gdk::Key::Tab => FieldKey::Next,
            gdk::Key::ISO_Left_Tab => FieldKey::Previous,
            _ => return glib::Propagation::Proceed,
        };
        if w.key(key, &text.text()) {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    text.add_controller(keys);
    let focus = gtk::EventControllerFocus::new();
    let (w, weak) = (writer.clone(), text.downgrade());
    focus.connect_leave(move |_| {
        // Another window has the keyboard for a moment: the field finds it again.
        let window = weak
            .upgrade()
            .and_then(|text| text.root().and_downcast::<gtk::Window>());
        if window.is_none_or(|window| window.is_active()) {
            w.left();
        }
    });
    text.add_controller(focus);
}

/// X11 tells late that the former selection of this field is gone, and GTK then takes away the new one: what is typed would
/// come before the address instead of replacing it.
fn keep_selected(text: &gtk::Text, is_filling: &Rc<Cell<bool>>, is_fresh: &Rc<Cell<bool>>) {
    let (is_filling, fresh) = (is_filling.clone(), is_fresh.clone());
    text.connect_cursor_position_notify(move |text| {
        if is_filling.get() || !fresh.replace(false) || text.selection_bounds().is_some() {
            return;
        }
        // In another program, the user has selected something, which the middle button of the mouse gives.
        let window = text.root().and_downcast::<gtk::Window>();
        if window.is_some_and(|window| window.is_active()) {
            let text = text.clone();
            // Before the next key.
            glib::idle_add_local_full(glib::Priority::HIGH, move || {
                text.select_region(0, -1);
                glib::ControlFlow::Break
            });
        }
    });
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let fresh = is_fresh.clone();
    keys.connect_key_pressed(move |_, _, _, _| {
        fresh.set(false);
        glib::Propagation::Proceed
    });
    text.add_controller(keys);
    let clicks = gtk::GestureClick::new();
    clicks.set_button(0);
    clicks.set_propagation_phase(gtk::PropagationPhase::Capture);
    let fresh = is_fresh.clone();
    clicks.connect_pressed(move |_, _, _, _| fresh.set(false));
    text.add_controller(clicks);
}

/// GTK only knows the fonts of the system, and the ones that are files.
fn give_font(folder: &Path) {
    thread_local! {
        static IS_GIVEN: RefCell<bool> = const { RefCell::new(false) };
    }
    if IS_GIVEN.replace(true) {
        return;
    }
    let path = folder.join("atkinson-hyperlegible-mono.ttf");
    let is_there = fs::metadata(&path).is_ok_and(|file| file.len() == FONT.len() as u64);
    if !is_there && fs::write(&path, FONT).is_err() {
        // The text is then written with a font of the system.
        return;
    }
    if let Ok(path) = CString::new(path.as_os_str().as_bytes()) {
        // SAFETY: the text ends with a zero and is only read during the call. No configuration means the
        // current one, which is the one of GTK.
        unsafe { FcConfigAppFontAddFile(std::ptr::null_mut(), path.as_ptr()) };
    }
}

#[link(name = "fontconfig")]
unsafe extern "C" {
    fn FcConfigAppFontAddFile(config: *mut c_void, file: *const c_char) -> c_int;
}
