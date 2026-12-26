//! Windows integration. Together with the engine, this is the only module allowed to use `unsafe`,
//! because the Win32 API has no safe equivalent.
#![allow(unsafe_code)]

pub mod applications;
mod capture;
pub mod clipboard;
pub mod clock;
pub mod dialogs;
pub mod field;
pub mod files;
pub mod gesture;
pub mod handover;
pub mod hash;
pub mod hello;
pub mod instance;
pub mod memory;
mod panel;
pub mod process;
pub mod reader;
pub mod sandbox;
pub mod seal;
pub mod shell;
pub mod signature;
pub mod surface;
pub mod text;
pub mod wake;
pub mod window;

/// The rest of the browser only reads its `message`, and makes an `empty` one when an object is missing.
pub use windows::core::{Error, Result};
