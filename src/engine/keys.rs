//! The keyboard of a place that Brume draws itself.

#[cfg(target_os = "linux")]
pub use super::backend::input::listen_to_keys as listen;
#[cfg(windows)]
pub use super::backend::keys::{listen_at_the_door, listen_to_keys as listen};
