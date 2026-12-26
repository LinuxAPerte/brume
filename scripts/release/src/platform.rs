//! The fingerprints and the encryption of the program itself: only the Windows account that made the key can read it.
#![allow(dead_code, unsafe_code)]

#[path = "../../../src/platform/windows/hash.rs"]
pub mod hash;
#[path = "../../../src/platform/windows/seal.rs"]
pub mod seal;
#[path = "../../../src/platform/secret.rs"]
pub mod secret;
