//! What the installer and the uninstaller say to the user, and how they wait for an answer.

#[cfg(windows)]
use std::cell::Cell;
use std::{fmt::Display, sync::atomic::AtomicUsize, time::Duration};

use crate::{
    failure::Failure,
    platform::dialog::{self, Answer, Dialog},
    screens::{Language, Screen},
};
#[cfg(windows)]
use crate::{platform::dialog::View, styles::Style};

/// Time left to a Brume that is closing, before asking the user to close it.
const FIRST_PATIENCE: Duration = Duration::from_secs(3);
/// The same, once the user said that it is closed. Erasing the data of the session can take this long.
const PATIENCE: Duration = Duration::from_secs(20);

pub struct Conversation {
    pub language: Language,
    /// Asks nothing and shows nothing.
    pub is_quiet: bool,
    /// The style of the pictures of Brume.
    #[cfg(windows)]
    pub style: Cell<Style>,
}

impl Conversation {
    pub fn new(language: Language, is_quiet: bool) -> Self {
        Self {
            language,
            is_quiet,
            #[cfg(windows)]
            style: Cell::new(Style::Simple),
        }
    }

    pub fn ask(&self, screen: &Screen, has_desktop_shortcut: Option<bool>) -> Answer {
        let dialog = self.dialog(screen, has_desktop_shortcut);
        answer_or_refusal(&dialog, dialog::ask(&dialog))
    }

    fn dialog(&self, screen: &Screen, has_desktop_shortcut: Option<bool>) -> Dialog {
        let dialog = screen.dialog(self.language, has_desktop_shortcut);
        #[cfg(windows)]
        if screen.shows_brume() {
            return Dialog {
                view: View::Rising(self.style.get()),
                ..dialog
            };
        }
        dialog
    }

    /// Says something that has no answer. In quiet mode, it goes to the error output.
    pub fn tell(&self, screen: &Screen) {
        if self.is_quiet {
            let dialog = screen.dialog(self.language, None);
            eprintln!("{}\n{}", dialog.title, dialog.text);
        } else {
            self.ask(screen, None);
        }
    }

    /// Does the work, and again each time the user has closed the program that was in the way. `work`
    /// receives the time it may wait for this program, and tells the step it has reached: there is a screen
    /// for each. `None` if the user gives up.
    pub fn work<T: Send>(
        &self,
        steps: &[Screen],
        work: impl Fn(Duration, &AtomicUsize) -> Result<T, Failure> + Sync,
    ) -> Result<Option<T>, Failure> {
        if self.is_quiet {
            return work(PATIENCE, &AtomicUsize::new(0)).map(Some);
        }
        let steps: Vec<_> = (steps.iter()).map(|step| self.dialog(step, None)).collect();
        let mut patience = FIRST_PATIENCE;
        loop {
            let result = dialog::show_progress(&steps, |reached| work(patience, reached));
            let question = match result {
                Err(Failure::ProgramInUse) => Screen::ProgramInUse,
                Err(Failure::DataInUse) => Screen::DataInUse,
                result => return result.map(Some),
            };
            if self.ask(&question, None).button != 0 {
                return Ok(None);
            }
            patience = PATIENCE;
        }
    }
}

/// A question that cannot be shown goes to the error output, and is refused.
fn answer_or_refusal(dialog: &Dialog, answer: Result<Answer, impl Display>) -> Answer {
    answer.unwrap_or_else(|error| {
        eprintln!("{}\n{}\n{error}", dialog.title, dialog.text);
        Answer {
            button: dialog.buttons.len(),
            choice: 0,
            is_checked: false,
        }
    })
}
