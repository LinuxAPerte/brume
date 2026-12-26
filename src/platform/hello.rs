//! Proof that the user is there, asked by the system: a face, a fingerprint or a code.

pub use super::system::hello::ask;

#[cfg_attr(
    all(target_os = "linux", not(test)),
    expect(dead_code, reason = "Linux has no common way to ask for it")
)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Answer {
    Verified,
    /// The user gave up, or was not recognised.
    Refused,
    /// This computer cannot ask for it, or it is not set up.
    Unavailable,
}
