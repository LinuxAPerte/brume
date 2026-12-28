//! The buttons and the choices of the window. They are those of GTK, for the keyboard and the screen readers, but Brume
//! draws them.

use gtk::{StateFlags, accessible::Property, prelude::*};

use super::{
    Dialog,
    page::{Area, Part},
    paint::State,
    window::current,
};

/// Every control looks as Brume draws it, whatever the theme of the desktop is.
pub const STYLE: &str = "
    .brume, .brume * {
        all: unset;
    }
";

/// Each one draws itself, and says its text to the screen readers. `area` is in pixels, and `scale` of them make a point of
/// GTK.
pub fn create(dialog: &Dialog, part: Part, area: Area, scale: i32) -> gtk::Widget {
    let text = match part {
        Part::Title => &dialog.title,
        Part::Text => &dialog.text,
        Part::Fact(index) => &dialog.facts[index].text,
        Part::Choice(index) => &dialog.choices[index],
        Part::CheckBox => dialog
            .check_box
            .as_ref()
            .map_or(&dialog.title, |(text, _)| text),
        Part::Button(index) => &dialog.buttons[index],
    };
    let control: gtk::Widget = match part {
        Part::Title | Part::Text | Part::Fact(_) => gtk::DrawingArea::builder()
            .accessible_role(gtk::AccessibleRole::Label)
            .can_target(false)
            .build()
            .upcast(),
        Part::Button(_) => gtk::Button::new().upcast(),
        Part::Choice(index) => {
            let is_chosen = index == dialog.chosen;
            let choice = gtk::ToggleButton::builder()
                .active(is_chosen)
                .focusable(is_chosen)
                .build();
            choice.connect_toggled(|choice| choice.set_focusable(choice.is_active()));
            choice.upcast()
        }
        Part::CheckBox => gtk::ToggleButton::builder()
            .active(dialog.check_box.as_ref().is_some_and(|(_, is_on)| *is_on))
            .build()
            .upcast(),
    };
    let button = control.downcast_ref::<gtk::Button>();
    let picture = match (button, control.downcast_ref::<gtk::DrawingArea>()) {
        (None, Some(text)) => text.clone(),
        _ => gtk::DrawingArea::new(),
    };
    let owner = button.map(|button| button.downgrade());
    picture.set_draw_func(move |_, context, _, _| {
        let button = owner.as_ref().and_then(|owner| owner.upgrade());
        if let Some(window) = current() {
            let _ = window.draw_part(context, part, area, button.as_ref());
        }
    });
    if let Some(button) = button {
        button.set_child(Some(&picture));
        button.connect_state_flags_changed(move |_, _| picture.queue_draw());
        button.add_css_class("brume");
    }
    control.set_size_request(area.width / scale, area.height / scale);
    control.update_property(&[Property::Label(text)]);
    control
}

/// Gives also whether it has to show that the mouse is over it, and that it is chosen.
pub fn state(button: &gtk::Button) -> (State, [bool; 2]) {
    let flags = button.state_flags();
    let state = State {
        has_focus: button.has_focus(),
        is_pressed: flags.contains(StateFlags::ACTIVE),
        is_disabled: flags.contains(StateFlags::INSENSITIVE),
        ..State::default()
    };
    let is_lit = flags.contains(StateFlags::PRELIGHT);
    (state, [is_lit, is_checked(button.upcast_ref())])
}

pub fn check(control: &gtk::Widget) {
    if let Some(choice) = control.downcast_ref::<gtk::ToggleButton>() {
        choice.set_active(true);
    }
}

/// What draws a control is in it, except for a text.
pub fn draw_again(control: &gtk::Widget) {
    match control.first_child() {
        Some(picture) => picture.queue_draw(),
        None => control.queue_draw(),
    }
}

pub fn is_checked(control: &gtk::Widget) -> bool {
    control
        .downcast_ref::<gtk::ToggleButton>()
        .is_some_and(ToggleButtonExt::is_active)
}
