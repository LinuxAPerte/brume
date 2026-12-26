//! English texts of the dialogs.

use super::{Folders, Offers, Screen, Words};
#[cfg(windows)]
use crate::platform::dialog::StyleWords;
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
    pub const SHIELD: &str = "The shield in the address bar counts what is blocked.";
}
#[cfg(target_os = "linux")]
mod system {
    pub const REGISTRATION: &str = "Step 4 of 4: writing down the version.";
    pub const MENU: &str = "the menu of the applications";
    pub const NAME: &str = "The system";
    pub const ERASED: &str = "Delete my data: bookmarks and settings";
    pub const FORGOTTEN: &str = "Cookies, cache and history are erased on exit.";
    pub const SHIELD: &str = "The shield in the address bar turns the blocker off for a site.";
}

pub const OFFERS: Offers = Offers {
    data_choices: ["Keep my data", system::ERASED],
    desktop_shortcut: "Desktop shortcut",
    promises: [
        "This installer sends nothing over the Internet.",
        "Brume blocks ads and trackers, and cleans links.",
        system::FORGOTTEN,
    ],
    first_steps: [
        "Are your bookmarks in another browser? Settings, then Import.",
        system::SHIELD,
        "Do you have the Mullvad VPN? Its mode is next to the address bar.",
    ],
};

#[cfg(windows)]
pub const STYLES: StyleWords = StyleWords {
    labels: [
        "Simple: light and modern, without pixels.",
        "Pixel: the first style of Brume, drawn in pixels.",
    ],
    pictures: ["See Simple larger", "See Pixel larger"],
    trials: ["Try Simple for real", "Try Pixel for real"],
    shades: ["See in the dark", "See in the light"],
    hints: [
        "Tick at least one style.",
        "Pixel is already in the program: you will be able to add it in the settings, without any download.",
        "Simple is already in the program: you will be able to add it in the settings, without any download.",
        "You will go from one style to the other whenever you want, without restarting Brume.",
    ],
    face_to_face: "Both styles, side by side",
    back: "Back",
};

pub fn words(screen: &Screen) -> Words {
    let (title, text, buttons): (_, String, &[_]) = match screen {
        Screen::Install { version, folder } => (
            "Install Brume",
            format!(
                "Version {version}, for you only.\nFolder: {}",
                folder.display()
            ),
            &["Install", "Cancel"],
        ),
        Screen::Update { from, to } => (
            "Update Brume",
            format!(
                "Version {from} is installed. Version {to} will replace it. Your data is kept."
            ),
            &["Update", "Cancel"],
        ),
        #[cfg(windows)]
        Screen::UpdateWithStyle { from, to } => (
            "Update Brume",
            format!(
                "Version {from} is installed. Version {to} will replace it. Your data and your style are kept. \
                 Brume also has a new style, Simple."
            ),
            &["Update", "See the new style", "Cancel"],
        ),
        #[cfg(windows)]
        Screen::Styles {
            version,
            folder,
            is_update,
        } => (
            "Choose your style",
            if *is_update {
                format!("Update to version {version}.\nYour data is kept.")
            } else {
                format!("Brume {version}, for you only.\nFolder: {}", folder.display())
            },
            if *is_update {
                &["Update", "Cancel"]
            } else {
                &["Install", "Cancel"]
            },
        ),
        #[cfg(windows)]
        Screen::Trial { is_open } => (
            "Trying Brume",
            if *is_open {
                "Brume is open, with example pages and without the Internet. Close its window to come back here."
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
        #[cfg(windows)]
        Screen::FirstStyle(_) => (
            "Which one opens first?",
            "You can change whenever you want.".into(),
            &["Continue", "Cancel"],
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
        Screen::Installed { version } => (
            "Brume is installed",
            format!("Version {version}. You will find it in {}.", system::MENU),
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
