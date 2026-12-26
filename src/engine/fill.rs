//! Writes a saved login in a page, with `View::fill`.

#[cfg(windows)]
use serde_json::Value;

use crate::storage::vault::Password;

/// Function that receives the origin, the name and the password. The page must not see it.
#[cfg(windows)]
pub(super) const SCRIPT: &str = include_str!("fill.js");

#[cfg_attr(
    target_os = "linux",
    expect(dead_code, reason = "passwords are not kept on Linux yet")
)]
pub struct Filling {
    pub origin: String,
    pub username: String,
    pub password: Password,
}

#[cfg_attr(
    target_os = "linux",
    expect(dead_code, reason = "passwords are not kept on Linux yet")
)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome {
    Filled,
    /// The site asks for the password on the next page.
    NameOnly,
    NoForm,
    /// The form sends what it holds without encryption.
    Unsafe,
    OtherSite,
}

#[cfg(windows)]
impl Outcome {
    /// Reads what the script returned.
    pub(super) fn read(answer: &Value) -> Self {
        match answer.as_str() {
            Some("filled") => Self::Filled,
            Some("name-only") => Self::NameOnly,
            Some("unsafe") => Self::Unsafe,
            Some("other-site") => Self::OtherSite,
            // Without an answer, the page has just been replaced.
            _ => Self::NoForm,
        }
    }
}
