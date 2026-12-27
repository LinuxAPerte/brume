//! The questions and the messages, in one window with the drawings of Brume.

pub mod art;
#[cfg_attr(windows, path = "windows/canvas.rs")]
#[cfg_attr(target_os = "linux", path = "linux/canvas.rs")]
mod canvas;
#[cfg(windows)]
#[path = "windows/cards.rs"]
mod cards;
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
#[cfg(windows)]
#[path = "windows/motion.rs"]
mod motion;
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
pub use progress::show_progress;
use window::Window;

#[cfg(windows)]
use crate::styles::Style;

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

/// The real pictures of Brume on a page.
#[cfg(windows)]
#[derive(Clone, Copy, PartialEq)]
pub enum View {
    None,
    /// One on each choice, in the order of `Style::ALL`.
    Choices,
    /// One that comes out of the hills. A work shows it little by little.
    Rising(Style),
}

#[derive(Clone)]
pub struct Dialog {
    pub mood: Mood,
    pub title: String,
    pub text: String,
    pub facts: Vec<Fact>,
    #[cfg(windows)]
    pub view: View,
    /// One of them can be chosen.
    pub choices: Vec<String>,
    /// The one that is chosen at the start, which is always the first one on Linux.
    #[cfg(windows)]
    pub chosen: usize,
    /// Text of the check box, and whether it is ticked at the start.
    pub check_box: Option<(String, bool)>,
    /// The first one answers to the Enter key.
    pub buttons: Vec<String>,
    /// The one that has the keyboard at the start, which is always the first one on Linux.
    #[cfg(windows)]
    pub focused: usize,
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

/// Puts a text in the clipboard, where it stays as long as the window is open.
#[cfg(target_os = "linux")]
pub fn copy(text: &str) {
    use gtk::prelude::DisplayExt;
    if let Some(display) = gtk::gdk::Display::default() {
        display.clipboard().set_text(text);
    }
}
