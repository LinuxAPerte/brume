//! The uninstaller, from its question to the deletion of itself.

use crate::{
    conversation::Conversation,
    failure::Failure,
    places::Places,
    screens::{Folders, Screen},
    uninstall,
};
#[cfg(windows)]
use crate::{failure::at, options::Options, platform::copy};

/// Tells whether Brume is uninstalled at the end.
pub fn run(places: &Places, user: &Conversation) -> bool {
    let has_data = places.data.symlink_metadata().is_ok();
    let mut deletes_data = false;
    if !user.is_quiet {
        let answer = user.ask(&Screen::Uninstall { has_data }, None);
        if answer.button != 0 {
            return false;
        }
        deletes_data = has_data && answer.choice == 1;
    }
    let result = user.work(&[Screen::Uninstalling], |patience, _| {
        uninstall::run(places, deletes_data, patience)
    });
    let report = match result {
        Ok(Some(report)) => report,
        Ok(None) => return false,
        Err(failure) => {
            user.tell(&match &failure {
                Failure::ProgramInUse => Screen::ProgramInUse,
                Failure::DataInUse => Screen::DataInUse,
                Failure::AlreadyAtWork => Screen::AlreadyAtWork,
                Failure::Undone(fault) => Screen::NotUninstalled(fault),
                Failure::Unfinished(fault) => Screen::PartlyUninstalled(fault),
            });
            return false;
        }
    };
    // Windows does not delete a program that is running: the copy does the rest when this one ends, after its last
    // dialog. Linux does.
    #[cfg(windows)]
    let rest = copy::start(&Options::for_copy(places, user)).map_err(at(&places.program));
    #[cfg(target_os = "linux")]
    let rest = uninstall::finish(places);
    if !user.is_quiet {
        let folders = Folders {
            program: &places.program,
            data: &places.data,
        };
        user.tell(&Screen::Uninstalled(&report, folders));
    }
    if let Err(fault) = rest {
        user.tell(&Screen::LeftBehind(&fault));
        return false;
    }
    true
}

/// The end of the work, done by the copy.
#[cfg(windows)]
pub fn finish(places: &Places, user: &Conversation) -> bool {
    copy::wait_for_the_other();
    let result = uninstall::finish(places);
    if let Err(fault) = &result {
        user.tell(&Screen::LeftBehind(fault));
    }
    let deletion = copy::delete_after_the_end();
    if let Err(fault) = &deletion {
        user.tell(&Screen::LeftBehind(fault));
    }
    result.is_ok() && deletion.is_ok()
}
