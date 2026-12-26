//! A work cut in steps, which are shown one after the other.

use std::{
    panic,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

use super::{Dialog, events, window::Window};

/// Each step stays this long, even when its work takes less: nobody could read what was done.
const STEP_TIME: Duration = Duration::from_millis(700);
/// The bar reaches the end of the step a little sooner.
const FILLING_TIME: Duration = Duration::from_millis(550);
/// A work that fails sooner shows no step.
const SHORT_WORK: Duration = Duration::from_millis(100);

/// How far the steps are.
#[derive(Clone, Copy)]
pub struct Progress {
    step: usize,
    count: usize,
    since: Instant,
}

impl Progress {
    pub fn new(step: usize, count: usize) -> Self {
        Self {
            step,
            count,
            since: Instant::now(),
        }
    }

    /// Part of the bar that is filled. Without animations, a step fills its part at once.
    pub fn filled(&self, is_animated: bool) -> f32 {
        let part = self.since.elapsed().as_secs_f32() / FILLING_TIME.as_secs_f32();
        let part = if is_animated { part.min(1.0) } else { 1.0 };
        (self.step as f32 + part) / self.count as f32
    }
}

/// Does the work on another thread, which tells the step that it has reached. There is a dialog for each
/// step. It never shows one that has not started. Its only button is disabled, as the work cannot be left
/// in the middle.
pub fn show_progress<T: Send, E: Send>(
    dialogs: &[Dialog],
    work: impl FnOnce(&AtomicUsize) -> Result<T, E> + Send,
) -> Result<T, E> {
    let reached = AtomicUsize::new(0);
    let start = Instant::now();
    let mut steps = Steps {
        dialogs,
        shown: None,
    };
    thread::scope(|scope| {
        let worker = scope.spawn(|| work(&reached));
        while !worker.is_finished() {
            events::wait(Duration::from_millis(10));
            if start.elapsed() >= SHORT_WORK {
                steps.advance(reached.load(Ordering::Relaxed));
            }
        }
        let result = (worker.join()).unwrap_or_else(|error| panic::resume_unwind(error))?;
        while !steps.advance(dialogs.len()) {
            events::wait(Duration::from_millis(10));
        }
        Ok(result)
    })
}

struct Steps<'a> {
    dialogs: &'a [Dialog],
    /// The current step, and when it appeared.
    shown: Option<(usize, Instant)>,
}

impl Steps<'_> {
    /// Shows the next step if the work has reached it and the current one was seen. Tells whether all of
    /// them were.
    fn advance(&mut self, reached: usize) -> bool {
        let next = match self.shown {
            None => 0,
            Some((step, since)) if step < reached && since.elapsed() >= STEP_TIME => step + 1,
            Some(_) => return false,
        };
        let Some(dialog) = self.dialogs.get(next) else {
            return true;
        };
        let progress = Progress::new(next, self.dialogs.len());
        // Without the dialog, the work still goes to its end.
        let _ = Window::open().and_then(|window| window.show(dialog, Some(progress)));
        self.shown = Some((next, Instant::now()));
        false
    }
}

#[cfg(all(test, windows))]
mod tests {
    use windows::core::w;

    use super::{super::events::tests::out_of_sight, *};
    use crate::{
        install::Step,
        screens::{Language, Screen},
    };

    fn dialogs() -> [Dialog; 4] {
        Step::ALL.map(|step| Screen::Installing(step).dialog(Language::English, None))
    }

    #[test]
    fn every_step_of_a_short_work_is_shown() {
        out_of_sight(w!("brume-setup-steps"), || {
            let start = Instant::now();
            let result: Result<_, ()> = show_progress(&dialogs(), |reached| {
                reached.store(3, Ordering::Relaxed);
                Ok(7)
            });
            assert_eq!(result, Ok(7));
            assert!(start.elapsed() >= STEP_TIME * 4);
            let window = Window::open().unwrap();
            let shown = window.shown.borrow();
            assert_eq!(shown.as_ref().unwrap().dialog.text, dialogs()[3].text);
        });
    }

    #[test]
    fn a_failure_does_not_wait_for_the_steps() {
        out_of_sight(w!("brume-setup-failure"), || {
            let start = Instant::now();
            let result: Result<(), _> = show_progress(&dialogs(), |_| Err(7));
            assert_eq!(result, Err(7));
            assert!(start.elapsed() < STEP_TIME * 4);
        });
    }

    #[test]
    fn the_bar_goes_from_one_end_to_the_other() {
        let progress = Progress::new(0, 4);
        assert!(progress.filled(true) < 0.25);
        assert_eq!(progress.filled(false), 0.25);
        assert_eq!(Progress::new(3, 4).filled(false), 1.0);
    }
}
