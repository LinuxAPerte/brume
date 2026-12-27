use std::{io, path::PathBuf};

use super::*;
use crate::uninstall::Data;

fn fault() -> Fault {
    Fault {
        place: r"C:\place".into(),
        reason: io::Error::other("reason"),
    }
}

fn reports() -> Vec<Report> {
    [
        Data::Missing,
        Data::Kept,
        Data::Deleted,
        Data::LinkedTo(PathBuf::from(r"C:\linked")),
        Data::Left(fault()),
    ]
    .into_iter()
    .flat_map(|data| {
        let with_others = match data {
            Data::Missing => Some((Data::Missing, true)),
            Data::Kept => Some((Data::Kept, true)),
            _ => None,
        };
        [Some((data, false)), with_others]
    })
    .flatten()
    .map(|(data, has_other_files)| Report {
        data,
        has_other_files,
    })
    .collect()
}

/// Calls `check` with the English and the French dialog of every screen.
fn for_each_screen(check: impl Fn(Dialog, Dialog)) {
    let fault = fault();
    let reports = reports();
    let folder = Path::new(r"C:\folder");
    let folders = Folders {
        program: folder,
        data: Path::new(r"C:\data"),
    };
    let (from, to, version) = ("0.1.0", "0.2.0", "0.2.0");
    let mut screens = vec![
        Screen::Install { version },
        Screen::Update { from, to },
        #[cfg(windows)]
        Screen::UpdateWithStyle { from, to },
        #[cfg(windows)]
        Screen::Styles {
            version,
            chosen: Style::Simple,
            can_try: true,
            is_tried: false,
            is_update: false,
        },
        #[cfg(windows)]
        Screen::Styles {
            version,
            chosen: Style::Pixel,
            can_try: false,
            is_tried: true,
            is_update: true,
        },
        #[cfg(windows)]
        Screen::Trial { is_open: false },
        #[cfg(windows)]
        Screen::Trial { is_open: true },
        #[cfg(windows)]
        Screen::TrialFailed(&fault),
        Screen::InstallAgain { version },
        Screen::Downgrade { from, to },
        Screen::Installing(Step::Files),
        Screen::Installing(Step::Replacement),
        Screen::Installing(Step::Shortcuts),
        Screen::Installing(Step::Registration),
        Screen::Installed {
            version,
            is_update: false,
        },
        Screen::Installed {
            version,
            is_update: true,
        },
        #[cfg(target_os = "linux")]
        Screen::NotReady {
            text: "sudo reason",
            has_command: true,
        },
        Screen::StyleNotKept(&fault),
        Screen::NotOpened(&fault),
        Screen::NotInstalled(&fault),
        Screen::PartlyInstalled(&fault),
        Screen::Damaged,
        Screen::Uninstall { has_data: true },
        Screen::Uninstall { has_data: false },
        Screen::Uninstalling,
        Screen::NotUninstalled(&fault),
        Screen::PartlyUninstalled(&fault),
        Screen::LeftBehind(&fault),
        Screen::ProgramInUse,
        Screen::DataInUse,
        Screen::AlreadyAtWork,
        Screen::NoUserFolder,
        Screen::WrongOption("--option"),
    ];
    screens.extend((reports.iter()).map(|report| Screen::Uninstalled(report, folders)));
    for screen in screens {
        check(
            screen.dialog(Language::English, Some(true)),
            screen.dialog(Language::French, Some(true)),
        );
    }
}

fn texts(dialog: &Dialog) -> Vec<&str> {
    let check_box = dialog.check_box.iter().map(|(text, _)| text);
    let facts = dialog.facts.iter().map(|fact| &fact.text);
    [&dialog.title, &dialog.text]
        .into_iter()
        .chain(facts)
        .chain(&dialog.choices)
        .chain(&dialog.buttons)
        .chain(check_box)
        .map(String::as_str)
        .collect()
}

#[test]
fn every_text_exists_in_both_languages() {
    for_each_screen(|english, french| {
        let (english, french) = (texts(&english), texts(&french));
        assert_eq!(english.len(), french.len(), "{english:?} {french:?}");
        for (english, french) in english.into_iter().zip(french) {
            assert!(!english.is_empty() && !french.is_empty());
            // These texts come from Windows or from the user.
            let is_given = [r"C:\place", "--option", "sudo reason"]
                .iter()
                .any(|text| english.starts_with(text));
            assert!(english != french || is_given, "{english:?}");
            assert!(!english.contains('\'') && !french.contains('\''));
        }
    });
}

#[test]
fn both_languages_name_the_same_things() {
    for_each_screen(|english, french| {
        let (english, french) = (texts(&english).concat(), texts(&french).concat());
        for name in [
            "0.1.0",
            "0.2.0",
            r"C:\place",
            "reason",
            r"C:\folder",
            r"C:\data",
            r"C:\linked",
        ] {
            assert_eq!(
                english.contains(name),
                french.contains(name),
                "{name}: {english} {french}"
            );
        }
    });
}
