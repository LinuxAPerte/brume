//! English texts of the dialogs.

use super::{Folders, Offers, Screen, Words};
use crate::{
    install::Step,
    uninstall::{Data, Report},
};

/// The words that depend on the system.
#[cfg(windows)]
mod system {
    pub const REGISTRATION: &str = "Step 4 of 4: adding Brume to the apps of Windows.";
    pub const MENU: &str = "the Start menu";
    pub const NAME: &str = "Windows";
    pub const ERASED: &str =
        "Delete my data: bookmarks, settings, saved passwords and the sites that stay signed in";
    pub const FORGOTTEN: &str =
        "Cookies, cache and history are erased on exit, except for the sites that you keep.";
}
#[cfg(target_os = "linux")]
mod system {
    pub const REGISTRATION: &str = "Step 4 of 4: writing down the version.";
    pub const MENU: &str = "the menu of the applications";
    pub const NAME: &str = "The system";
    pub const ERASED: &str = "Delete my data: bookmarks and settings";
    pub const FORGOTTEN: &str = "Cookies, cache and history are erased on exit.";
}

pub const OFFERS: Offers = Offers {
    data_choices: ["Keep my data", system::ERASED],
    desktop_shortcut: "Desktop shortcut",
    promises: [
        "This installer sends nothing over the Internet.",
        "Brume blocks ads and trackers, and cleans links.",
        system::FORGOTTEN,
    ],
    #[cfg(windows)]
    styles: [
        "Simple: light and modern.",
        "Pixel: drawn in pixels, with a retro look.",
    ],
};

#[cfg(windows)]
const TRY: &str = "Try it first";

pub fn words(screen: &Screen) -> Words {
    let (title, text, buttons): (_, String, &[_]) = match screen {
        Screen::Install { version } => (
            "Install Brume",
            format!("Version {version}, for you only."),
            &["Install", "Cancel"],
        ),
        Screen::Update { from, to } => (
            "Update Brume",
            format!("You go from version {from} to {to}. Your data is kept."),
            &["Update", "Cancel"],
        ),
        #[cfg(windows)]
        Screen::UpdateWithStyle { from, to } => (
            "Update Brume",
            format!(
                "You go from version {from} to {to}. Your data and your style are kept. There is also a new style, \
                 Simple."
            ),
            &["Update", "See the new style", "Cancel"],
        ),
        #[cfg(windows)]
        Screen::Styles {
            version,
            can_try,
            is_update,
            ..
        } => (
            "Choose your style",
            if *is_update {
                format!("Update to version {version}. Your data is kept.")
            } else {
                format!("Brume {version}. You can change the style whenever you want.")
            },
            match (is_update, can_try) {
                (true, true) => &["Update", TRY, "Cancel"],
                (true, false) => &["Update", "Cancel"],
                (false, true) => &["Install", TRY, "Cancel"],
                (false, false) => &["Install", "Cancel"],
            },
        ),
        #[cfg(windows)]
        Screen::Trial { is_open } => (
            "Trying Brume",
            if *is_open {
                "Brume is open, with a short guide and without the Internet. Close its window to come back here."
            } else {
                "Getting ready in a temporary folder. It will be deleted after the trial."
            }
            .into(),
            &["Close"],
        ),
        #[cfg(windows)]
        Screen::TrialFailed(fault) => (
            "The trial did not work",
            format!("You can still install Brume.\n\n{fault}"),
            &["Continue"],
        ),
        Screen::InstallAgain { version } => (
            "Install Brume again",
            format!("Version {version} is already installed. Your data is kept."),
            &["Install again", "Cancel"],
        ),
        Screen::Downgrade { from, to } => (
            "Go back to an older version?",
            format!(
                "Version {from} is installed. Version {to}, which is older, will replace it. Your \
                 data is kept, but the older version may not be able to read it."
            ),
            &["Replace", "Cancel"],
        ),
        Screen::Installing(step) => (
            "Installing…",
            match step {
                Step::Files => "Step 1 of 4: copying the files.",
                Step::Replacement => "Step 2 of 4: putting Brume in place.",
                Step::Shortcuts => "Step 3 of 4: creating the shortcuts.",
                Step::Registration => system::REGISTRATION,
            }
            .into(),
            &["Close"],
        ),
        Screen::Installed { version, is_update } => (
            if *is_update {
                "Brume is up to date"
            } else {
                "Brume is installed"
            },
            if *is_update {
                format!("You have version {version}. Your data is still there.")
            } else {
                format!(
                    "You will find it in {}.\nAre your bookmarks in another browser? Settings, then Import.",
                    system::MENU
                )
            },
            &["Open Brume", "Close"],
        ),
        #[cfg(target_os = "linux")]
        Screen::NotReady { text, has_command } => (
            "Brume is installed, but something is missing",
            (*text).to_owned(),
            if *has_command {
                &["Check again", "Copy the command", "Close"]
            } else {
                &["Check again", "Close"]
            },
        ),
        Screen::StyleNotKept(fault) => (
            "Your style was not kept",
            format!("Brume is installed. You can choose its style in the settings.\n\n{fault}"),
            &["Continue"],
        ),
        Screen::NotOpened(fault) => ("Brume did not open", fault.to_string(), &["Close"]),
        Screen::NotInstalled(fault) => (
            "Brume was not installed",
            format!("{}\n\nNothing was changed.", fault),
            &["Close"],
        ),
        Screen::PartlyInstalled(fault) => (
            "Brume was not installed",
            format!(
                "{}\n\nThe previous files could not all be put back. Start this installer again.",
                fault
            ),
            &["Close"],
        ),
        Screen::Damaged => (
            "This installer is damaged",
            "It is incomplete, or it was changed. Nothing was installed. Download Brume again."
                .into(),
            &["Close"],
        ),
        Screen::Uninstall { has_data } => (
            "Uninstall Brume?",
            if *has_data {
                "What should happen to your data?".into()
            } else {
                "Brume and its shortcuts will be removed.".into()
            },
            &["Uninstall", "Cancel"],
        ),
        Screen::Uninstalling => (
            "Uninstalling…",
            "This can take a few seconds.".into(),
            &["Close"],
        ),
        Screen::Uninstalled(report, folders) => (
            "Brume is uninstalled",
            uninstalled(report, folders),
            &["Close"],
        ),
        Screen::NotUninstalled(fault) => (
            "Brume was not uninstalled",
            format!("{}\n\nNothing was changed.", fault),
            &["Close"],
        ),
        Screen::PartlyUninstalled(fault) => (
            "Brume is not completely uninstalled",
            format!(
                "{}\n\nYour data is still there. Start the uninstallation again.",
                fault
            ),
            &["Close"],
        ),
        Screen::LeftBehind(fault) => (
            "Something is left",
            format!(
                "Brume is uninstalled, but this could not be deleted. You can delete it yourself.\n\n{}",
                fault
            ),
            &["Close"],
        ),
        Screen::ProgramInUse => (
            "Close Brume to continue",
            "Brume is open. Close its window, then choose “Try again”.".into(),
            &["Try again", "Cancel"],
        ),
        Screen::DataInUse => (
            "Your data is in use",
            "Brume or another program is using it, so nothing was deleted. Close this program, then \
             choose “Try again”."
                .into(),
            &["Try again", "Cancel"],
        ),
        Screen::AlreadyAtWork => (
            "Brume is already being installed or uninstalled",
            "Wait until it is done, then start again.".into(),
            &["Close"],
        ),
        Screen::NoUserFolder => (
            "Brume cannot find your user folder",
            format!("{} does not say where it is. Nothing was changed.", system::NAME),
            &["Close"],
        ),
        Screen::WrongOption(option) => ("Unknown option", (*option).into(), &["Close"]),
    };
    Words {
        title: title.into(),
        text,
        buttons,
    }
}

fn uninstalled(report: &Report, folders: &Folders) -> String {
    let others = report.has_other_files.then(|| {
        format!(
            "This folder was kept, because it has files that do not come from Brume:\n{}",
            folders.program.display()
        )
    });
    let data = match &report.data {
        Data::Missing => "Nothing is left.".into(),
        Data::Kept => format!(
            "Your data was kept in this folder:\n{}",
            folders.data.display()
        ),
        Data::Deleted => "Your data was deleted.".into(),
        Data::LinkedTo(target) => format!(
            "Your data was in another folder, which was not deleted:\n{}",
            target.display()
        ),
        Data::Left(fault) => format!(
            "Part of your data could not be deleted. You can delete this folder yourself:\n{fault}"
        ),
    };
    match (&report.data, others) {
        (_, None) => data,
        (Data::Missing, Some(others)) => others,
        (_, Some(others)) => format!("{data}\n\n{others}"),
    }
}
