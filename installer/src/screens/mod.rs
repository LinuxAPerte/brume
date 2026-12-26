//! The dialogs, with their texts in both languages.

mod english;
mod french;

use std::path::Path;

use crate::{
    failure::Fault,
    install::Step,
    platform::{
        dialog::{
            Dialog, Fact, Mood,
            art::{ICON_COOKIE, ICON_EYE_SLASH, ICON_SHIELD_CHECK, ICON_SUITCASE, ICON_TUNNEL},
        },
        folders,
    },
    uninstall::Report,
};
#[cfg(windows)]
use crate::{platform::dialog::StyleWords, styles::Style};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Language {
    English,
    French,
}

impl Language {
    pub fn of_system() -> Self {
        if folders::speaks_french() {
            Self::French
        } else {
            Self::English
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        [Self::English, Self::French]
            .into_iter()
            .find(|language| language.code() == code)
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::French => "fr",
        }
    }
}

/// In every dialog that asks something, the first button accepts and the last one refuses.
pub enum Screen<'a> {
    Install {
        version: &'a str,
        folder: &'a Path,
    },
    Update {
        from: &'a str,
        to: &'a str,
    },
    /// The update of a version that had only one style. The button in the middle shows the other one.
    #[cfg(windows)]
    UpdateWithStyle {
        from: &'a str,
        to: &'a str,
    },
    /// The page of the styles, which goes with `style_words`, and which is also the offer to install.
    #[cfg(windows)]
    Styles {
        version: &'a str,
        folder: &'a Path,
        is_update: bool,
    },
    /// While Brume shows its example pages.
    #[cfg(windows)]
    Trial {
        is_open: bool,
    },
    #[cfg(windows)]
    TrialFailed(&'a Fault),
    /// Which one of these styles is shown at the start.
    #[cfg(windows)]
    FirstStyle(&'a [Style]),
    InstallAgain {
        version: &'a str,
    },
    Downgrade {
        from: &'a str,
        to: &'a str,
    },
    Installing(Step),
    Installed {
        version: &'a str,
    },
    /// Installed, but this computer lacks something. The text says what, and has the command to type if there is one.
    #[cfg(target_os = "linux")]
    NotReady {
        text: &'a str,
        has_command: bool,
    },
    /// Brume is installed, but it did not keep the choice.
    StyleNotKept(&'a Fault),
    NotOpened(&'a Fault),
    NotInstalled(&'a Fault),
    PartlyInstalled(&'a Fault),
    Damaged,
    Uninstall {
        has_data: bool,
    },
    Uninstalling,
    Uninstalled(&'a Report, Folders<'a>),
    NotUninstalled(&'a Fault),
    PartlyUninstalled(&'a Fault),
    LeftBehind(&'a Fault),
    ProgramInUse,
    DataInUse,
    AlreadyAtWork,
    NoUserFolder,
    WrongOption(&'a str),
}

/// Folders named at the end of the uninstallation.
#[derive(Clone, Copy)]
pub struct Folders<'a> {
    pub program: &'a Path,
    pub data: &'a Path,
}

struct Words {
    title: String,
    text: String,
    buttons: &'static [&'static str],
}

/// The texts that do not depend on the screen.
struct Offers {
    data_choices: [&'static str; 2],
    desktop_shortcut: &'static str,
    /// What Brume does for the privacy of the user.
    promises: [&'static str; 3],
    /// What to look at once it is installed.
    first_steps: [&'static str; 3],
}

impl Screen<'_> {
    /// `has_desktop_shortcut` is the state of its box, if the question has one.
    pub fn dialog(&self, language: Language, has_desktop_shortcut: Option<bool>) -> Dialog {
        let (words, offers) = match language {
            Language::English => (english::words(self), &english::OFFERS),
            Language::French => (french::words(self), &french::OFFERS),
        };
        let choices = match self {
            Self::Uninstall { has_data: true } => offers.data_choices.to_vec(),
            #[cfg(windows)]
            Self::FirstStyle(styles) => {
                let labels = style_words(language).labels;
                styles.iter().map(|&style| labels[style as usize]).collect()
            }
            _ => Vec::new(),
        };
        let facts = match self {
            Self::Install { .. }
            | Self::Update { .. }
            | Self::InstallAgain { .. }
            | Self::Installing(_) => Some((
                [&ICON_EYE_SLASH, &ICON_SHIELD_CHECK, &ICON_COOKIE],
                offers.promises,
            )),
            Self::Installed { .. } => Some((
                [&ICON_SUITCASE, &ICON_SHIELD_CHECK, &ICON_TUNNEL],
                offers.first_steps,
            )),
            _ => None,
        };
        Dialog {
            mood: self.mood(),
            title: words.title,
            text: words.text,
            facts: facts
                .into_iter()
                .flat_map(|(icons, texts)| icons.into_iter().zip(texts))
                .map(|(icon, text)| Fact {
                    icon,
                    text: text.to_owned(),
                })
                .collect(),
            choices: choices.into_iter().map(str::to_owned).collect(),
            check_box: has_desktop_shortcut
                .map(|is_ticked| (offers.desktop_shortcut.to_owned(), is_ticked)),
            buttons: words.buttons.iter().map(|&text| text.to_owned()).collect(),
        }
    }

    fn mood(&self) -> Mood {
        match self {
            Self::Install { .. } | Self::Update { .. } | Self::InstallAgain { .. } => {
                Mood::Welcoming
            }
            Self::Installing(_) | Self::Uninstalling => Mood::Working,
            Self::Installed { .. } => Mood::Happy,
            #[cfg(windows)]
            Self::UpdateWithStyle { .. } | Self::Styles { .. } => Mood::Welcoming,
            #[cfg(windows)]
            Self::FirstStyle(_) => Mood::Asking,
            #[cfg(windows)]
            Self::Trial { .. } => Mood::Working,
            #[cfg(windows)]
            Self::TrialFailed(_) => Mood::Sad,
            Self::Uninstall { .. } | Self::ProgramInUse | Self::DataInUse | Self::AlreadyAtWork => {
                Mood::Asking
            }
            #[cfg(target_os = "linux")]
            Self::NotReady { .. } => Mood::Asking,
            Self::Uninstalled(..) => Mood::Leaving,
            Self::Downgrade { .. } | Self::Damaged | Self::LeftBehind(_) => Mood::Alarmed,
            Self::StyleNotKept(_)
            | Self::NotOpened(_)
            | Self::NotInstalled(_)
            | Self::PartlyInstalled(_)
            | Self::NotUninstalled(_)
            | Self::PartlyUninstalled(_)
            | Self::NoUserFolder
            | Self::WrongOption(_) => Mood::Sad,
        }
    }
}

#[cfg(windows)]
pub fn style_words(language: Language) -> &'static StyleWords {
    match language {
        Language::English => &english::STYLES,
        Language::French => &french::STYLES,
    }
}

#[cfg(test)]
mod tests;
