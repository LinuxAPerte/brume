//! What the user copies from the interface.

use gtk::{gdk, glib, prelude::*};

use super::{Error, Result};

/// Puts a text in the clipboard, in place of what it had.
pub fn copy(text: &str) -> Result<()> {
    let display = gdk::Display::default().ok_or_else(|| Error::new("there is no screen"))?;
    display.clipboard().set_text(text);
    Ok(())
}

/// Puts a picture there, from its file.
pub fn copy_picture(png: &[u8], _width: u32, _height: u32, _colors: &[u8]) -> Result<()> {
    let display = gdk::Display::default().ok_or_else(|| Error::new("there is no screen"))?;
    let picture = gdk::Texture::from_bytes(&glib::Bytes::from(png))
        .map_err(|_| Error::new("the picture cannot be read"))?;
    display.clipboard().set_texture(&picture);
    Ok(())
}
