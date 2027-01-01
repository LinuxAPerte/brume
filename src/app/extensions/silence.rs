//! Whether the background code of an extension still answers. It is only asked when the user looks at the extensions: a
//! question keeps it awake.

use super::{App, SILENCE_TIMER};

/// Time that an extension can take to answer.
const PATIENCE: u32 = 3_000;

impl App {
    pub(super) fn ask_extensions(&mut self) {
        let Some(view) = self.any_page() else {
            return;
        };
        let queue = self.queue.clone();
        view.ask_backgrounds(move |id, has_answered| {
            let id = id.to_owned();
            queue.then(move |app| app.extension_heard(id, has_answered));
        });
        self.window.set_timer(SILENCE_TIMER, PATIENCE);
    }

    fn extension_heard(&mut self, id: String, has_answered: bool) {
        if !has_answered {
            self.extensions.silent.entry(id).or_insert(false);
        } else if self.extensions.silent.remove(&id) == Some(true) {
            self.extensions.known.revision += 1;
        }
    }

    pub(in crate::app) fn end_patience(&mut self) {
        self.window.stop_timer(SILENCE_TIMER);
        for is_late in self.extensions.silent.values_mut() {
            *is_late = true;
        }
        self.extensions.known.revision += 1;
    }
}
