//! The buttons and the choices of the window. They are those of GTK, for the keyboard and the screen readers, but Brume
//! draws them.

use std::rc::Rc;

use gtk::{StateFlags, accessible::Property, cairo, prelude::*};

use super::{
    Dialog,
    canvas::Canvas,
    look::Look,
    page::{Area, Part},
    paint::{self, State},
};

/// Every control looks as Brume draws it, whatever the theme of the desktop is.
pub const STYLE: &str = "
    .brume, .brume * {
        all: unset;
    }
";

/// The texts are drawn with the window: an empty control says them to the screen readers. `area` is in pixels, and
/// `scale` of them make a point of GTK.
pub fn create(
    look: &Rc<Look>,
    dialog: &Rc<Dialog>,
    part: Part,
    area: Area,
    scale: i32,
) -> gtk::Widget {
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
        Part::Choice(index) => gtk::ToggleButton::builder()
            .active(index == 0)
            .build()
            .upcast(),
        Part::CheckBox => gtk::ToggleButton::builder()
            .active(dialog.check_box.as_ref().is_some_and(|(_, is_on)| *is_on))
            .build()
            .upcast(),
    };
    if let Some(button) = control.downcast_ref::<gtk::Button>() {
        let picture = gtk::DrawingArea::new();
        let (look, dialog) = (look.clone(), dialog.clone());
        let owner = button.downgrade();
        picture.set_draw_func(move |_, context, _, _| {
            if let Some(button) = owner.upgrade() {
                let state = state(&button);
                let _ = draw(context, &look, &dialog, part, area, state, scale);
            }
        });
        button.set_child(Some(&picture));
        button.connect_state_flags_changed(move |_, _| picture.queue_draw());
        button.add_css_class("brume");
    }
    control.set_size_request(area.width / scale, area.height / scale);
    control.update_property(&[Property::Label(text)]);
    control
}

fn state(button: &gtk::Button) -> State {
    let flags = button.state_flags();
    let shown = |is_on| if is_on { 255 } else { 0 };
    State {
        has_focus: button.has_focus(),
        is_pressed: flags.contains(StateFlags::ACTIVE),
        is_disabled: flags.contains(StateFlags::INSENSITIVE),
        light: shown(flags.contains(StateFlags::PRELIGHT)),
        checked: shown(is_checked(button.upcast_ref())),
    }
}

pub fn is_checked(control: &gtk::Widget) -> bool {
    control
        .downcast_ref::<gtk::ToggleButton>()
        .is_some_and(ToggleButtonExt::is_active)
}

fn draw(
    context: &cairo::Context,
    look: &Look,
    dialog: &Dialog,
    part: Part,
    area: Area,
    state: State,
    scale: i32,
) -> Result<(), cairo::Error> {
    let mut canvas = Canvas::new(area.width, area.height);
    let all = Area { x: 0, y: 0, ..area };
    paint::control(&mut canvas, look, dialog, part, all, state);
    canvas.show(context, scale)
}
