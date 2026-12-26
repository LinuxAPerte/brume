//! What Brume asks of the operating system. `system` is the one for which Brume is built: each one has its
//! own folder and gives the same functions. The types that they share are in this folder.

#[cfg(windows)]
#[path = "windows/mod.rs"]
mod system;
#[cfg(target_os = "linux")]
#[path = "linux/mod.rs"]
mod system;

pub mod dialogs;
pub mod field;
pub mod hello;
pub mod secret;
pub mod signature;
pub mod surface;
pub mod window;

#[cfg(target_os = "linux")]
pub use system::socket;
pub use system::{
    Error, Result, applications, clipboard, clock, files, hash, instance, memory, process, sandbox,
    seal, shell, wake,
};
#[cfg(windows)]
pub use system::{handover, text};
