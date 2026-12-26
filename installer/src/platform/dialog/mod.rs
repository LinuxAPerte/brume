//! The questions and the messages, in one window with the drawings of Brume.

pub mod art;
#[cfg_attr(windows, path = "windows/canvas.rs")]
#[cfg_attr(target_os = "linux", path = "linux/canvas.rs")]
mod canvas;
#[cfg(windows)]
#[path = "windows/cards.rs"]
mod cards;
#[cfg(windows)]
#[path = "windows/cards_page.rs"]
mod cards_page;
#[cfg(all(windows, test))]
#[path = "windows/cards_tests.rs"]
mod cards_tests;
mod colors;
#[cfg_attr(windows, path = "windows/controls.rs")]
#[cfg_attr(target_os = "linux", path = "linux/controls.rs")]
mod controls;
#[cfg_attr(windows, path = "windows/events.rs")]
#[cfg_attr(target_os = "linux", path = "linux/events.rs")]
mod events;
#[cfg_attr(windows, path = "windows/look.rs")]
#[cfg_attr(target_os = "linux", path = "linux/look.rs")]
mod look;
mod page;
mod paint;
#[cfg(windows)]
#[path = "windows/pictures.rs"]
mod pictures;
mod pixels;
mod progress;
#[cfg_attr(windows, path = "windows/window.rs")]
#[cfg_attr(target_os = "linux", path = "linux/window.rs")]
mod window;

#[cfg(target_os = "linux")]
use gtk::glib::BoolError as Error;
#[cfg(windows)]
use windows::core::Error;

use art::Icon;
#[cfg(windows)]
pub use cards::{Cards, StyleWords};
pub use progress::show_progress;
use window::Window;

type Result<T> = std::result::Result<T, Error>;

/// What the stroke shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    Welcoming,
    Working,
    Happy,
    Asking,
    Leaving,
    Alarmed,
    Sad,
}

#[derive(Clone)]
pub struct Fact {
    pub icon: &'static Icon,
    pub text: String,
}

#[derive(Clone)]
pub struct Dialog {
    pub mood: Mood,
    pub title: String,
    pub text: String,
    pub facts: Vec<Fact>,
    /// One of them can be chosen. The first one is chosen at the start.
    pub choices: Vec<String>,
    /// Text of the check box, and whether it is ticked at the start.
    pub check_box: Option<(String, bool)>,
    /// The first one answers to the Enter key.
    pub buttons: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub struct Answer {
    /// Position of the button. The last one when the dialog was closed in another way.
    pub button: usize,
    /// Position of the choice.
    pub choice: usize,
    pub is_checked: bool,
}

/// Shows the dialog and waits for the answer.
pub fn ask(dialog: &Dialog) -> Result<Answer> {
    Window::open()?.ask(dialog)
}

/// Shows the page of the styles and waits for the answer, or for a style to try: see `Cards::trial`.
#[cfg(windows)]
pub fn ask_styles(dialog: &Dialog, cards: &mut Cards) -> Result<Answer> {
    Window::open()?.ask_styles(dialog, cards)
}

/// Puts a text in the clipboard, where it stays as long as the window is open.
#[cfg(target_os = "linux")]
pub fn copy(text: &str) {
    use gtk::prelude::DisplayExt;
    if let Some(display) = gtk::gdk::Display::default() {
        display.clipboard().set_text(text);
    }
}
