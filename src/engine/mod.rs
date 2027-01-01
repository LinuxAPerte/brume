//! The web engine, as the rest of the browser sees it.
//!
//! This folder holds what is the same for every engine: the words of the browser, without any type of
//! an engine or of a system. `backend` is the engine of the system for which Brume is built. Each one has
//! its own folder and gives the same types with the same functions, so that nothing else changes.
//!
//! An engine that lacks something says so with the types that are already there: it never sends the event,
//! `Download::can_resume` is false, `View::engine_process`, `View::finder`, `View::frame_number` and
//! `Environment::graphics_memory` are `None`.

#[cfg(windows)]
#[path = "webview2/mod.rs"]
mod backend;
#[cfg(target_os = "linux")]
#[path = "webkit/mod.rs"]
mod backend;

/// WebKitGTK asks this question itself.
#[cfg(any(windows, test))]
mod answers;
pub mod content;
pub mod dialogs;
pub mod downloads;
pub mod environment;
mod events;
pub mod fill;
pub mod keys;
pub mod outgoing;
pub mod requests;
pub mod shares;
pub mod sign_in;
pub mod view;

#[cfg(target_os = "linux")]
pub use backend::{extensions, kept::KeptCookie};
pub use events::{
    Failure, Key, KeyPress, LoadError, Navigation, OutsideLink, ViewClient, ViewEvent,
};
