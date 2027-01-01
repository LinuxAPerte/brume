//! The main window: a normal resizable window whose title bar is drawn by the interface.

pub use super::system::window::{Cover, ViewHost, Window, run};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindowEvent {
    /// A queue has something to read.
    Wake,
    Resized,
    #[cfg_attr(
        target_os = "linux",
        expect(dead_code, reason = "a window does not know its place on Linux")
    )]
    Moved,
    FocusChanged(bool),
    CloseRequested,
    /// Maybe not by the user.
    #[cfg(windows)]
    CloseSuggested,
    Timer(usize),
    /// Another start of the browser sent something, see `instance`.
    Incoming,
    /// The system changed its colours, or how much it moves.
    ThemeChanged,
}

/// Position and size of the window in physical pixels, as stored between two starts.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DragArea {
    Move,
    ResizeTop,
}
