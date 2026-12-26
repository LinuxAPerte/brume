//! Everything that depends on the system. This is the only module allowed to use `unsafe`, because some calls
//! have no safe equivalent.
#![allow(unsafe_code)]

pub mod dialog;

#[cfg_attr(windows, path = "windows/files.rs")]
#[cfg_attr(target_os = "linux", path = "linux/files.rs")]
pub mod files;
#[cfg_attr(windows, path = "windows/folders.rs")]
#[cfg_attr(target_os = "linux", path = "linux/folders.rs")]
pub mod folders;
#[cfg_attr(windows, path = "windows/hash.rs")]
#[cfg_attr(target_os = "linux", path = "linux/hash.rs")]
pub mod hash;
#[cfg_attr(windows, path = "windows/process.rs")]
#[cfg_attr(target_os = "linux", path = "linux/process.rs")]
pub mod process;
#[cfg_attr(windows, path = "windows/registry.rs")]
#[cfg_attr(target_os = "linux", path = "linux/registry.rs")]
pub mod registry;
#[cfg_attr(windows, path = "windows/shortcut.rs")]
#[cfg_attr(target_os = "linux", path = "linux/shortcut.rs")]
pub mod shortcut;

#[cfg(windows)]
#[path = "windows/command_line.rs"]
pub mod command_line;
#[cfg(windows)]
#[path = "windows/copy.rs"]
pub mod copy;
#[cfg(target_os = "linux")]
#[path = "linux/fonts.rs"]
mod fonts;
#[cfg(target_os = "linux")]
#[path = "linux/requirements.rs"]
pub mod requirements;
