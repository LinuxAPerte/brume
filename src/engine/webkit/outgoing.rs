//! Requests of a page that wait for a decision before they leave. WebKit offers this only to a program that
//! runs inside its own process of the page, where the page could reach it.

use crate::{
    engine::view::View,
    platform::{Error, Result},
};

/// Nothing makes one here, because no request is ever held.
pub struct OutgoingRequest {
    pub url: String,
    pub body: Vec<u8>,
}

impl OutgoingRequest {
    pub fn refuse(self) {}
}

impl View {
    pub fn hold_requests(&self, _is_held: bool) -> Result<()> {
        Err(Error::new("requests cannot be held on Linux"))
    }
}
