//! The installer, from its first question to the start of Brume.

use std::{process::Command, sync::atomic::Ordering};

#[cfg(windows)]
use crate::trial;
use crate::{
    conversation::Conversation,
    entry,
    failure::{Failure, at},
    install::{self, Step},
    package::Package,
    places::Places,
    platform::folders,
    screens::Screen,
    styles::{self, Style},
};

/// Before this version, Brume had only the style in pixels.
const FIRST_WITH_STYLES: [u32; 2] = [0, 4];

/// Tells whether Brume is installed at the end. `styles` were chosen on the command line.
pub fn run(places: &Places, package: &Package, styles: &[Style], user: &Conversation) -> bool {
    let Some(wanted) = offer(places, package, styles, user) else {
        return false;
    };
    if let Some(&style) = wanted.styles.first() {
        user.style.set(style);
    }
    let result = user.work(&Step::ALL.map(Screen::Installing), |patience, reached| {
        let reach = |step| reached.store(step as usize, Ordering::Relaxed);
        install::run(
            places,
            package,
            wanted.has_desktop_shortcut,
            patience,
            reach,
        )?;
        Ok(styles::keep(places, &wanted.styles).err())
    });
    match result {
        Ok(Some(None)) => {}
        Ok(Some(Some(fault))) => user.tell(&Screen::StyleNotKept(&fault)),
        Ok(None) => return false,
        Err(failure) => {
            user.tell(&match &failure {
                Failure::ProgramInUse | Failure::DataInUse => Screen::ProgramInUse,
                Failure::AlreadyAtWork => Screen::AlreadyAtWork,
                Failure::Undone(fault) => Screen::NotInstalled(fault),
                Failure::Unfinished(fault) => Screen::PartlyInstalled(fault),
            });
            return false;
        }
    }
    #[cfg(target_os = "linux")]
    if !is_ready(places, user) {
        return true;
    }
    let installed = Screen::Installed {
        version: package.version,
        is_update: wanted.is_update,
    };
    if !user.is_quiet && user.ask(&installed, None).button == 0 {
        open(places, user);
    }
    true
}

/// Says what this computer lacks, until nothing is missing or the user gives up.
#[cfg(target_os = "linux")]
fn is_ready(places: &Places, user: &Conversation) -> bool {
    use crate::platform::{dialog, requirements};
    while let Some(text) = requirements::missing(&places.launcher(), user.language.code()) {
        let commands = requirements::commands(&text);
        let has_command = !commands.is_empty();
        let screen = Screen::NotReady {
            text: &text,
            has_command,
        };
        if user.is_quiet {
            user.tell(&screen);
            return false;
        }
        match user.ask(&screen, None).button {
            0 => {}
            1 if has_command => dialog::copy(&commands),
            _ => return false,
        }
    }
    true
}

/// What the user asked for.
struct Wanted {
    has_desktop_shortcut: bool,
    /// Empty to change nothing. The first one is shown.
    styles: Vec<Style>,
    /// Whether an older version is there.
    is_update: bool,
}

/// Asks what to do. Nothing after a refusal.
fn offer(
    places: &Places,
    package: &Package,
    styles: &[Style],
    user: &Conversation,
) -> Option<Wanted> {
    let installed = entry::installed_version(places);
    let version = package.version;
    let has_styles = |version: &str| numbers(version) >= FIRST_WITH_STYLES.to_vec();
    let is_former =
        (installed.as_deref()).is_some_and(|from| !has_styles(from) && has_styles(version));
    // Without settings, the new Brume would take the user for a new one, and show the other style.
    let kept = if is_former && styles.is_empty() && !styles::has_settings(places) {
        &[Style::Pixel]
    } else {
        styles
    };
    let is_update = (installed.as_deref()).is_some_and(|from| numbers(from) < numbers(version));
    let wanted = |has_desktop_shortcut| Wanted {
        has_desktop_shortcut,
        styles: kept.to_vec(),
        is_update,
    };
    if user.is_quiet {
        return Some(wanted(false));
    }
    user.style.set(match kept {
        [style, ..] => *style,
        [] => styles::shown(places),
    });
    // An update leaves the desktop as the user arranged it, unless the box is ticked.
    let has_box = !places.desktop.exists() && folders::has_desktop_shortcuts();
    let shortcut = has_box.then_some(installed.is_none());
    match installed.as_deref() {
        None if !styles::has_settings(places) => {
            return choose_style(package, styles, shortcut, false, user);
        }
        Some(from) if is_former && styles.is_empty() => {
            let screen = Screen::UpdateWithStyle { from, to: version };
            let answer = user.ask(&screen, shortcut);
            let shortcut = shortcut.and(Some(answer.is_checked));
            return match answer.button {
                0 => Some(wanted(answer.is_checked)),
                1 => choose_style(package, &[Style::Pixel], shortcut, true, user),
                _ => None,
            };
        }
        _ => {}
    }
    let screen = match installed.as_deref() {
        None => Screen::Install { version },
        Some(installed) if installed == version => Screen::InstallAgain { version },
        Some(installed) if numbers(installed) > numbers(version) => Screen::Downgrade {
            from: installed,
            to: version,
        },
        Some(installed) => Screen::Update {
            from: installed,
            to: version,
        },
    };
    let answer = user.ask(&screen, shortcut);
    (answer.button == 0).then(|| wanted(answer.is_checked))
}

/// Asks for the style, which can be tried first. Those that the user `has` stay in the settings. Nothing after a refusal.
fn choose_style(
    package: &Package,
    has: &[Style],
    shortcut: Option<bool>,
    is_update: bool,
    user: &Conversation,
) -> Option<Wanted> {
    #[cfg(windows)]
    let can_try = trial::is_possible();
    // Brume cannot cut its demonstration from the network there.
    #[cfg(target_os = "linux")]
    let can_try = false;
    let mut chosen = has.first().copied().unwrap_or(Style::Simple);
    let (mut shortcut, mut is_tried) = (shortcut, false);
    let answer = loop {
        let screen = Screen::Styles {
            version: package.version,
            chosen,
            can_try,
            is_tried,
            is_update,
        };
        let answer = user.ask(&screen, shortcut);
        chosen = Style::ALL[answer.choice];
        if !can_try || answer.button != 1 {
            break answer;
        }
        (shortcut, is_tried) = (shortcut.and(Some(answer.is_checked)), true);
        #[cfg(windows)]
        try_first(package, chosen, user);
    };
    let others = has.iter().copied().filter(|style| *style != chosen);
    (answer.button == 0).then(|| Wanted {
        has_desktop_shortcut: answer.is_checked,
        styles: [chosen].into_iter().chain(others).collect(),
        is_update,
    })
}

/// Opens Brume in this style, and waits for the end of it.
#[cfg(windows)]
fn try_first(package: &Package, style: Style, user: &Conversation) {
    let steps = [false, true].map(|is_open| Screen::Trial { is_open });
    let tried = user.work(&steps, |_, reached| {
        trial::run(package, style, reached).map_err(Failure::Undone)
    });
    if let Err(Failure::Undone(fault)) = tried {
        user.tell(&Screen::TrialFailed(&fault));
    }
}

/// The numbers of a version, to compare it with another one.
fn numbers(version: &str) -> Vec<u32> {
    version
        .split(['.', '-', '+'])
        .map_while(|number| number.parse().ok())
        .collect()
}

fn open(places: &Places, user: &Conversation) {
    let program = places.launcher();
    let started = Command::new(&program)
        .args(places.program_options())
        .current_dir(places.start_folder())
        .spawn();
    if let Err(error) = started {
        user.tell(&Screen::NotOpened(&at(&program)(error)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_by_number() {
        assert!(numbers("0.10.0") > numbers("0.9.9"));
        assert!(numbers("1.0.0") > numbers("0.99.0"));
        assert_eq!(numbers("0.2.0-beta"), numbers("0.2.0"));
    }
}
