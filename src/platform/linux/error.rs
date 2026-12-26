//! What goes wrong in the system or in the engine.

use gtk::glib;

#[derive(Debug, Clone, PartialEq)]
pub struct Error(String);

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    /// An object that should be there is missing.
    pub fn empty() -> Self {
        Self::new("something is missing in the engine")
    }

    pub fn message(&self) -> String {
        self.0.clone()
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::new(error.to_string())
    }
}

impl From<glib::Error> for Error {
    fn from(error: glib::Error) -> Self {
        Self::new(error.to_string())
    }
}
