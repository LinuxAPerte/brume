//! The encryption and the fingerprints of the program itself, to prepare its files.
#![allow(dead_code, unsafe_code)]

#[path = "../../src/platform/windows/hash.rs"]
pub mod hash;
#[path = "../../src/platform/windows/seal.rs"]
pub mod seal;
#[path = "../../src/platform/secret.rs"]
pub mod secret;
