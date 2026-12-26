//! The bars drawn by Brume, alone in a window of Windows, without an engine: `native_window [vertical] [dark] [question|prompt|password|arrival]
//! [scale]`. With `arrival`, a page comes in the new tab where the user types, six seconds later.
//! It also runs in Wine. The tabs can be chosen, closed and opened, and an address can be typed.
#![cfg_attr(windows, allow(unsafe_code))]

#[cfg(windows)]
#[path = "../src/platform/windows/capture.rs"]
#[allow(dead_code, reason = "this window is always seen")]
mod capture;

#[cfg(windows)]
#[path = "../src/platform/windows/gesture.rs"]
mod gesture;

#[cfg(windows)]
#[path = "../src/platform/windows/reader.rs"]
mod reader;

#[cfg(windows)]
#[path = "../src/platform/windows/panel.rs"]
mod panel;
#[cfg(windows)]
#[path = "../src/platform/windows/surface.rs"]
#[allow(dead_code, reason = "only the drawing is tried here")]
mod surface_of_windows;

#[cfg(windows)]
#[path = "../src/platform/windows/field.rs"]
#[allow(dead_code, reason = "only the typing is tried here")]
mod field_of_windows;

#[cfg(windows)]
#[path = "../src/platform/windows/clipboard.rs"]
#[allow(dead_code, reason = "only what is pasted is tried here")]
mod clipboard;
#[cfg(windows)]
#[path = "../src/platform/windows/text.rs"]
#[allow(dead_code, reason = "the clipboard uses a part of it")]
mod text;
#[cfg(windows)]
use windows::core::Result;

/// The names that the surface and the field expect around them.
#[cfg(windows)]
#[path = "."]
mod platform {
    #[path = "../src/platform/field.rs"]
    pub mod field;
    #[path = "../src/platform/surface.rs"]
    pub mod surface;

    mod system {
        pub(crate) use crate::{field_of_windows as field, surface_of_windows as surface};
    }
}

#[cfg(windows)]
#[path = "native_window/window.rs"]
mod window;

fn main() {
    #[cfg(windows)]
    window::run();
}
