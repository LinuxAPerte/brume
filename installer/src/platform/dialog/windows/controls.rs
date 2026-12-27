//! The buttons, the boxes and the texts of the window. They are those of Windows, for the keyboard and the
//! screen readers, but Brume draws them.

use windows::{
    Win32::{
        Foundation::{HWND, RECT, WPARAM},
        Graphics::Gdi::HDC,
        System::SystemServices::SS_OWNERDRAW,
        UI::{
            Controls::{BST_CHECKED, BST_HOT},
            Input::KeyboardAndMouse::IsWindowEnabled,
            WindowsAndMessaging::{
                BM_GETSTATE, BM_SETCHECK, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_NOTIFY,
                BS_PUSHBUTTON, BST_FOCUS, BST_PUSHED, CreateWindowExW, SendMessageW,
                WINDOW_EX_STYLE, WINDOW_STYLE, WM_SETFONT, WS_CHILD, WS_GROUP, WS_TABSTOP,
                WS_VISIBLE,
            },
        },
    },
    core::{HSTRING, Result, w},
};

use super::{
    Dialog,
    canvas::Canvas,
    colors::Font,
    look::Look,
    page::{Area, Page, Part},
    paint::State,
};

/// Whether this part is only read.
pub fn is_text(part: Part) -> bool {
    matches!(part, Part::Title | Part::Text | Part::Fact(_))
}

/// Adds to `window` the control of a part of the page.
pub fn create(
    window: HWND,
    look: &Look,
    dialog: &Dialog,
    page: &Page,
    (part, area): (Part, Area),
) -> Result<HWND> {
    let is_text = is_text(part);
    let (kind, words, font, is_ticked) = match part {
        Part::Title => {
            let is_large = page.has_large_title;
            (0, dialog.title.as_str(), Font::Title { is_large }, false)
        }
        Part::Text => (0, dialog.text.as_str(), Font::Text, false),
        Part::Fact(index) => (0, dialog.facts[index].text.as_str(), Font::Text, false),
        Part::Choice(index) => {
            let words = dialog.choices[index].as_str();
            (
                BS_AUTORADIOBUTTON,
                words,
                Font::Text,
                index == dialog.chosen,
            )
        }
        Part::CheckBox => {
            let check_box = dialog.check_box.as_ref();
            let (words, is_ticked) = check_box.map_or(("", false), |(text, is_on)| (text, *is_on));
            (BS_AUTOCHECKBOX, words, Font::Text, is_ticked)
        }
        Part::Button(index) => {
            let words = dialog.buttons[index].as_str();
            (BS_PUSHBUTTON, words, Font::Strong, false)
        }
    };
    // The arrows go from the first choice to the others, and the Tab key to the next group.
    let group = match part {
        Part::Choice(1..) => WINDOW_STYLE(0),
        _ => WS_GROUP | WS_TABSTOP,
    };
    let (class, style) = if is_text {
        (w!("STATIC"), WINDOW_STYLE(SS_OWNERDRAW.0) | WS_GROUP)
    } else {
        (
            w!("BUTTON"),
            WINDOW_STYLE((kind | BS_NOTIFY) as u32) | group,
        )
    };
    // SAFETY: the texts are zero-terminated and copied. The font lives as long as the look, which changes
    // only once the controls are gone.
    unsafe {
        let control = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            &HSTRING::from(words),
            style | WS_CHILD | WS_VISIBLE,
            area.x,
            area.y,
            area.width,
            area.height,
            Some(window),
            None,
            None,
            None,
        )?;
        let font = look.font(font).0 as usize;
        SendMessageW(control, WM_SETFONT, Some(WPARAM(font)), None);
        tick(control, is_ticked);
        Ok(control)
    }
}

/// Only changes the choices and the boxes.
pub fn tick(control: HWND, is_ticked: bool) {
    // SAFETY: plain call.
    unsafe {
        SendMessageW(
            control,
            BM_SETCHECK,
            Some(WPARAM(usize::from(is_ticked))),
            None,
        )
    };
}

/// The state of a control, then whether it is under the mouse and whether it is chosen: `Motion::light` gives what to show.
pub fn state(control: HWND) -> (State, [bool; 2]) {
    // SAFETY: plain queries.
    let (bits, is_enabled) = unsafe {
        let state = SendMessageW(control, BM_GETSTATE, None, None);
        (state.0 as u32, IsWindowEnabled(control).as_bool())
    };
    let state = State {
        has_focus: bits & BST_FOCUS != 0,
        is_pressed: bits & BST_PUSHED != 0,
        is_disabled: !is_enabled,
        ..State::default()
    };
    (state, [bits & BST_HOT != 0, bits & BST_CHECKED.0 != 0])
}

/// Draws a control in its own context, with `paint`.
pub fn draw(dc: HDC, place: &RECT, paint: impl FnOnce(&mut Canvas, Area)) {
    let all = Area {
        x: 0,
        y: 0,
        width: place.right - place.left,
        height: place.bottom - place.top,
    };
    if let Ok(mut canvas) = Canvas::new(dc, all.width, all.height) {
        paint(&mut canvas, all);
        canvas.show(dc, place);
    }
}
