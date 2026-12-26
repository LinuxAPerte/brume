//! What stops an installation or an uninstallation.

use std::{fmt, io, path::Path};

#[derive(Debug)]
pub enum Failure {
    /// Brume is open. Nothing was changed.
    ProgramInUse,
    /// Brume, or another program, holds the data. Nothing was changed.
    DataInUse,
    /// Another installer or uninstaller is at work. Nothing was changed.
    AlreadyAtWork,
    /// A step failed, but everything is as before.
    Undone(Fault),
    /// A step failed, and a part of the work stays done.
    Unfinished(Fault),
}

/// An error of Windows, with the file or the place that it is about.
#[derive(Debug)]
pub struct Fault {
    pub place: String,
    pub reason: io::Error,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let reason = self.reason.to_string();
        // Rust adds the number of the error, in English.
        let words = reason.split(" (os error").next().unwrap_or_default();
        write!(f, "{}\n{words}", self.place)
    }
}

/// Tells which place an error is about.
pub fn at(place: &Path) -> impl FnOnce(io::Error) -> Fault {
    let place = place.display().to_string();
    move |reason| Fault { place, reason }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_of_windows_has_no_number() {
        let text = at(Path::new("place"))(io::Error::from_raw_os_error(5)).to_string();
        assert!(text.starts_with("place\n") && text.len() > 10);
        assert!(!text.contains("os error"), "{text}");
    }
}
