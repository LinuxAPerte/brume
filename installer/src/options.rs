//! The command line. The options are described in `docs/development.md`.

use std::path::{self, PathBuf};

#[cfg(windows)]
use crate::{conversation::Conversation, places::Places};
use crate::{
    screens::Language,
    styles::{self, Style},
};

/// Obeyed even when another option is not understood.
pub const QUIET: &str = "--quiet";
const PLACES: &str = "--places";
const LANGUAGE: &str = "--language";
const STYLE: &str = "--style";
#[cfg(windows)]
const COPY: &str = "--copy";

#[derive(Debug, Default, PartialEq)]
pub struct Options {
    pub is_quiet: bool,
    /// Replaces the folders and the registry of the user.
    pub places: Option<PathBuf>,
    pub language: Option<Language>,
    /// Chosen on the command line. Empty without a choice: an update then changes nothing.
    pub styles: Vec<Style>,
    /// This program is the copy that ends an uninstallation.
    #[cfg(windows)]
    pub is_copy: bool,
}

impl Options {
    /// The error is the argument that is not understood.
    pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                QUIET => options.is_quiet = true,
                #[cfg(windows)]
                COPY => options.is_copy = true,
                PLACES => {
                    let folder = arguments.next().ok_or(argument)?;
                    options.places = Some(path::absolute(&folder).map_err(|_| folder)?);
                }
                LANGUAGE => {
                    let code = arguments.next().ok_or(argument)?;
                    options.language = Some(Language::from_code(&code).ok_or(code)?);
                }
                STYLE => {
                    let code = arguments.next().ok_or(argument)?;
                    options.styles = styles::from_option(&code).ok_or(code)?;
                }
                _ => return Err(argument),
            }
        }
        Ok(options)
    }

    /// The options of the copy that ends this uninstallation.
    #[cfg(windows)]
    pub fn for_copy(places: &Places, user: &Conversation) -> Vec<String> {
        let mut options = places.uninstaller_options();
        options.extend([COPY, LANGUAGE, user.language.code()].map(str::to_owned));
        if user.is_quiet {
            options.push(QUIET.into());
        }
        options
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(arguments: &[&str]) -> Result<Options, String> {
        Options::parse(arguments.iter().map(|&argument| argument.to_owned()))
    }

    #[test]
    fn command_line() {
        assert_eq!(parsed(&[]), Ok(Options::default()));
        let folder = if cfg!(windows) { r"C:\a b" } else { "/a b" };
        let options = parsed(&["--quiet", "--language", "fr", "--places", folder]).unwrap();
        assert!(options.is_quiet);
        assert_eq!(options.language, Some(Language::French));
        assert_eq!(options.places, Some(folder.into()));
        for wrong in [
            &["--places"][..],
            &["--places", ""],
            &["--language", "de"],
            &["--silent"],
            &["--style"],
            &["--style", "cells"],
            &["--style", "simple,pixel"],
            &["brume.exe"],
        ] {
            assert!(parsed(wrong).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn a_style_is_chosen_by_its_name() {
        for (code, styles) in [
            ("simple", &[Style::Simple][..]),
            ("pixel", &[Style::Pixel]),
            ("both", &[Style::Simple, Style::Pixel]),
        ] {
            assert_eq!(parsed(&["--style", code]).unwrap().styles, styles);
        }
    }
}
