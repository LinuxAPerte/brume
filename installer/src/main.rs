//! The installer of Brume, and its uninstaller. With the files of Brume at its end, this program
//! installs them. Without them, in the folder of Brume, it uninstalls it.
#![windows_subsystem = "windows"]

mod conversation;
mod data;
mod entry;
mod failure;
mod install;
mod installed;
mod names;
mod options;
mod package;
mod places;
mod platform;
mod removal;
mod screens;
mod setup;
mod styles;
#[cfg(test)]
mod test_folder;
#[cfg(windows)]
mod trial;
mod uninstall;
mod waiting;

use std::{env, fs, path::Path, process::ExitCode};

use conversation::Conversation;
use options::Options;
use places::Places;
use screens::{Language, Screen};

fn main() -> ExitCode {
    platform::process::prepare();
    let arguments: Vec<String> = (env::args_os().skip(1))
        .map(|argument| argument.to_string_lossy().into())
        .collect();
    let is_quiet = arguments.iter().any(|argument| argument == options::QUIET);
    let is_done = match Options::parse(arguments) {
        Ok(options) => run(&options),
        Err(argument) => {
            let user = Conversation {
                language: Language::of_system(),
                is_quiet,
            };
            user.tell(&Screen::WrongOption(&argument));
            false
        }
    };
    if is_done {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn run(options: &Options) -> bool {
    let user = Conversation {
        language: options.language.unwrap_or_else(Language::of_system),
        is_quiet: options.is_quiet,
    };
    let places = match &options.places {
        Some(root) => {
            let places = Places::under(root);
            // The system makes this folder for each user. Without it, the first step says what is wrong.
            let _ = fs::create_dir_all(places.start_folder());
            Some(places)
        }
        None => Places::of_user(),
    };
    let Some(places) = places else {
        user.tell(&Screen::NoUserFolder);
        return false;
    };
    #[cfg(windows)]
    if options.is_copy {
        return removal::finish(&places, &user);
    }
    let own_file = env::current_exe().and_then(fs::read).unwrap_or_default();
    if let Some(package) = package::open(&own_file) {
        return setup::run(&places, &package, &options.styles, &user);
    }
    // An installer that was cut has lost its files too: it must not offer to uninstall.
    if is_in(&places.program) {
        return removal::run(&places, &user);
    }
    user.tell(&Screen::Damaged);
    false
}

/// Whether this program is in this folder.
fn is_in(folder: &Path) -> bool {
    let own_folder =
        env::current_exe().and_then(|path| path.parent().unwrap_or(&path).canonicalize());
    own_folder.is_ok_and(|own| folder.canonicalize().is_ok_and(|folder| folder == own))
}
