//! What the user copies from the interface.

use gtk::{gdk, prelude::*};

use super::{Error, Result};

/// Puts a text in the clipboard, in place of what it had.
pub fn copy(text: &str) -> Result<()> {
    let display = gdk::Display::default().ok_or_else(|| Error::new("there is no screen"))?;
    display.clipboard().set_text(text);
    Ok(())
}
