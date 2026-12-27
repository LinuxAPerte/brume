//! The styles of Brume. Brume keeps the choice in its own settings: the installer only tells it.

#[cfg(windows)]
use std::fs;
use std::{
    io,
    process::Command,
    thread,
    time::{Duration, Instant},
};

use crate::{
    failure::{Fault, at},
    places::Places,
};

/// Brume answers at once. Beyond this time, something is wrong with it.
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    Simple,
    Pixel,
}

impl Style {
    pub const ALL: [Self; 2] = [Self::Simple, Self::Pixel];

    /// As Brume reads it on its command line.
    pub fn code(self) -> &'static str {
        match self {
            Self::Simple => "simple",
            Self::Pixel => "pixel",
        }
    }
}

/// Reads the option `--style`. With both, the simple one is shown first.
pub fn from_option(code: &str) -> Option<Vec<Style>> {
    if code == "both" {
        return Some(Style::ALL.to_vec());
    }
    let style = Style::ALL.into_iter().find(|style| style.code() == code);
    style.map(|style| vec![style])
}

/// Whether Brume already knows how the user wants it.
pub fn has_settings(places: &Places) -> bool {
    places.data.join("settings.json").exists()
}

/// The style that Brume shows. A user without settings is offered the first one.
#[cfg(windows)]
pub fn shown(places: &Places) -> Style {
    let settings = fs::read_to_string(places.data.join("settings.json")).unwrap_or_default();
    let words: String = settings.split_whitespace().collect();
    if words.contains(r#""style":"cells""#) {
        Style::Pixel
    } else {
        Style::Simple
    }
}

/// Tells the installed Brume what the user chose. It will show the first one. Nothing is done without a choice.
pub fn keep(places: &Places, chosen: &[Style]) -> Result<(), Fault> {
    // A Brume without settings starts like this by itself.
    let is_usual = chosen == [Style::Simple] && !has_settings(places);
    if chosen.is_empty() || is_usual {
        return Ok(());
    }
    let program = places.program_file();
    let codes: Vec<_> = chosen.iter().map(|style| style.code()).collect();
    let mut command = Command::new(&program);
    command
        .args(["--choose-styles", &codes.join(",")])
        .args(places.program_options())
        .current_dir(places.start_folder());
    run(&mut command).map_err(at(&program))
}

fn run(command: &mut Command) -> io::Result<()> {
    let mut brume = command.spawn()?;
    let deadline = Instant::now() + PATIENCE;
    loop {
        match brume.try_wait()? {
            Some(status) if status.success() => return Ok(()),
            Some(status) => return Err(io::Error::other(status.to_string())),
            None if Instant::now() >= deadline => {
                let _ = brume.kill();
                return Err(io::ErrorKind::TimedOut.into());
            }
            None => thread::sleep(Duration::from_millis(20)),
        }
    }
}
