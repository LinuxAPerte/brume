//! Starts the real program on hidden desktops, and uses its dialogs as a user would. Each test has its
//! own folder for everything that the program writes, the temporary folder and the registry included.

#![cfg(windows)]

mod harness;
#[path = "../../src/platform/windows/hash.rs"]
#[allow(unsafe_code)]
mod hash;
#[path = "../../src/platform/windows/registry.rs"]
#[allow(dead_code, unsafe_code)]
mod registry;
mod writer;

mod choice;
mod damaged;
mod keyboard;
mod life;
mod quiet;
mod styles;
mod trial;

use hash::sha256;
