//! The way of the keyboard from the page to a field of Brume. The user types meanwhile, and the engine of Windows gives the keyboard
//! in two steps: the page must never get these letters, and the field gets them late rather than never.

use serde_json::json;

use super::{App, shortcuts::Action, tab::Kind};
use crate::engine::view::View;

pub(super) const HANDOVER_TIMER: usize = 15;
/// By then, the engine has done what was asked before the shortcut, or it never will.
const LAST_STEP: u32 = 1000;
/// Longer than any address that is typed before the interface listens.
const MOST: usize = 2000;

impl App {
    /// The user goes to a field of Brume with a shortcut. Called before everything that waits in the queue: a quick typist is
    /// already at the next letter.
    pub(super) fn leave_page_to_type(&mut self) {
        let page = self.tabs.active().and_then(|tab| tab.view.as_ref());
        let is_late = page.is_some_and(View::refuse_late_keyboard);
        if is_late {
            self.window.set_timer(HANDOVER_TIMER, LAST_STEP);
        }
        if is_late || page.is_some_and(View::has_keyboard) {
            self.window.focus();
        }
    }

    pub(super) fn run_shortcut(&mut self, action: Action) {
        #[cfg(windows)]
        self.queue.reach_field();
        self.run_action(action);
        // No field came: the page is still what the user is looking at.
        if action.leads_to_a_field() && self.window.has_keyboard() && !self.layout.is_typing {
            self.focus_view();
        }
    }

    /// The engine of Windows throws away the keys of a page that has drawn nothing yet: until then, the window keeps the keyboard
    /// and the letters.
    pub(super) fn focus_interface(&self) {
        if self.native.is_none() && !self.outbox.drawn {
            self.window.focus();
        } else if let Some(interface) = &self.interface {
            interface.focus();
        }
    }

    pub(super) fn interface_has_drawn(&mut self) {
        if !self.outbox.ready || std::mem::replace(&mut self.outbox.drawn, true) {
            return;
        }
        if self.layout.wanted.take().is_some() {
            self.give_letters();
            self.focus_interface();
        } else if self.native.is_none() && self.window.has_keyboard() {
            self.focus_view();
        }
    }

    /// The pages can have the keyboard and the mouse again.
    pub(super) fn end_handover(&self) {
        self.window.stop_timer(HANDOVER_TIMER);
        let views = self.tabs.iter().filter_map(|tab| tab.any_view());
        views.for_each(|view| view.set_reachable(true));
    }

    /// A letter came while no field had the keyboard yet.
    pub(super) fn keep_letter(&mut self, letter: char) {
        crate::timeline::mark("a letter is kept");
        if !self.draws_as_a_page() {
            if let Some(native) = &self.native {
                native.bars.write(letter);
            }
            return;
        }
        let is_asked = self.layout.is_typing || self.layout.wanted.is_some();
        // On a new tab, a letter is for the address, even before the interface is there to say so.
        let is_new_tab = (self.tabs.active()).is_some_and(|tab| tab.kind == Kind::NewTab);
        if !is_asked && is_new_tab {
            self.focus_address();
        }
        if (is_asked || is_new_tab) && self.layout.letters.len() < MOST {
            self.layout.letters.push(letter);
            self.give_letters();
        }
    }

    /// The interface puts them before those that its field already has. It receives them after the request to open this field.
    pub(super) fn give_letters(&mut self) {
        if self.outbox.ready && self.layout.wanted.is_none() && !self.layout.letters.is_empty() {
            let text = std::mem::take(&mut self.layout.letters);
            self.send(&json!({ "type": "early", "text": text }));
        }
    }
}
