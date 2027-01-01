//! The page of the interface when Brume draws its bars itself: it holds what the bars do not have yet, the
//! panels, the questions and the settings. It is opened when one of them is needed, and
//! closed shortly after: its process uses more memory than all the rest of the interface.
//!
//! It covers the bars and takes the keyboard. So what a page does never brings it while the user is busy in the bars: the
//! end of a sentence would be written in the question of a site, and Enter would send it.

use std::{cell::RefCell, mem};

use brume_native::Interface;
use serde_json::Value;

use super::{
    App,
    tab::{Kind, Tab},
};

pub(super) const HELPER_TIMER: usize = 14;
/// Time during which the page stays once nothing needs it any more: the next panel then opens at once.
const PATIENCE: u32 = 5000;

#[derive(Default)]
pub struct Helper {
    /// It was asked for and has not answered yet.
    pub is_coming: bool,
    /// The page shows something that only it has.
    pub is_used: bool,
    /// It is closed at the end of this time.
    is_ending: bool,
    /// It listens, but the user is busy in the bars: it is not shown yet.
    is_waiting: bool,
    /// What it was told before it could listen.
    messages: RefCell<Vec<Value>>,
}

impl Helper {
    /// Keeps a message for the page to come. An answer to what it asked is worth nothing without it.
    pub fn keep(&self, message: &Value) {
        if matches!(message["type"].as_str(), Some("open")) {
            self.messages.borrow_mut().push(message.clone());
        }
    }

    pub fn has_messages(&self) -> bool {
        !self.messages.borrow().is_empty()
    }

    pub fn take_messages(&self) -> Vec<Value> {
        self.messages.take()
    }

    /// The page is gone.
    pub fn reset(&mut self) {
        self.is_coming = false;
        self.is_used = false;
        self.is_waiting = false;
    }
}

/// Whether the interface shows something else than its bars for this tab.
fn needs_page(tab: &Tab) -> bool {
    tab.kind == Kind::Settings || tab.problem.is_some() || tab.reader.is_shown()
}

impl App {
    /// The user writes in the bars, or uses a menu or a list there. What they ask for themselves comes at once.
    pub(super) fn must_wait_for_bars(&self) -> bool {
        let Some(native) = self.native.as_ref().filter(|_| !self.outbox.ready) else {
            return false;
        };
        native.bars.is_busy() && !native.helper.has_messages()
    }

    /// The page listens, and can be shown.
    pub(super) fn may_show_interface(&mut self) -> bool {
        let must_wait = self.must_wait_for_bars();
        if let Some(native) = &mut self.native {
            native.helper.is_waiting = must_wait;
        }
        !must_wait
    }

    fn needs_helper(&self) -> bool {
        let Some(native) = &self.native else {
            return false;
        };
        native.helper.is_used
            || native.helper.has_messages()
            // It was just given the keyboard, and can be slow to say that it uses it.
            || (self.outbox.ready && self.layout.is_typing)
            || self.layout.overlay
            // The bars draw the menu of a page themselves.
            || self.menu.as_ref().is_some_and(|menu| !menu.in_page)
            || self.needs_page_for_question()
            || self.shows_update()
            || !self.offer_state().is_null()
            || self.tabs.active().is_some_and(needs_page)
    }

    /// The bars ask most of the questions themselves.
    fn needs_page_for_question(&self) -> bool {
        let question = self.question_state();
        !question.is_null() && !brume_native::draws_question(&question)
    }

    /// The bars have their own search, but the page of the interface covers them while it is there: it then has its own.
    pub(super) fn find_in_bars(&mut self) -> bool {
        let Some(native) = self.native.as_ref().filter(|_| !self.outbox.ready) else {
            return false;
        };
        native.bars.change(Interface::open_find);
        self.layout.is_typing = true;
        true
    }

    /// The bars have their own list of the downloads. The page of the interface shows them instead when it covers the bars.
    pub(super) fn downloads_in_bars(&mut self) -> bool {
        let is_covered = self.outbox.ready;
        if let Some(native) = self.native.as_ref().filter(|_| is_covered) {
            native.bars.change(Interface::read_failures);
        }
        self.toggle_in_bars(Interface::toggle_list)
    }

    /// The bars have their own form for a bookmark. `data` can name one of a list.
    pub(super) fn bookmark_in_bars(&mut self, data: &Value) -> bool {
        let Some(native) = self.native.as_ref().filter(|_| !self.outbox.ready) else {
            return false;
        };
        let chosen = data["bookmark"].as_u64().map(|id| id as u32);
        native
            .bars
            .change(|interface| interface.toggle_form(chosen));
        self.layout.is_typing = native.bars.is_typing();
        true
    }

    /// The bars have their own panels of the site, of its accounts, without any password, and of the Mullvad mode, and
    /// their own palette.
    pub(super) fn toggle_in_bars(&mut self, toggle: fn(&mut Interface)) -> bool {
        let Some(native) = self.native.as_ref().filter(|_| !self.outbox.ready) else {
            return false;
        };
        native.bars.change(toggle);
        self.layout.is_typing = native.bars.is_typing();
        true
    }

    /// The page says whether it shows something that the bars do not have.
    pub(super) fn use_helper(&mut self, is_used: bool) {
        if let Some(native) = &mut self.native {
            native.helper.is_used = is_used;
        }
    }

    /// Opens the page of the interface when it is needed, and closes it some time after.
    pub(super) fn follow_needs(&mut self) {
        let must_wait = self.must_wait_for_bars();
        let is_needed = self.needs_helper();
        let has_page = self.interface.is_some();
        let Some(native) = &mut self.native else {
            return;
        };
        if is_needed && !must_wait && mem::take(&mut native.helper.is_waiting) {
            return self.listen_to_interface();
        }
        if is_needed {
            if native.helper.is_ending {
                native.helper.is_ending = false;
                self.window.stop_timer(HELPER_TIMER);
            }
            if !has_page && !must_wait && !native.helper.is_coming && self.engine.is_ready() {
                native.helper.is_coming = true;
                self.create_interface();
            }
        } else if has_page && !native.helper.is_ending {
            native.helper.is_ending = true;
            self.window.set_timer(HELPER_TIMER, PATIENCE);
        }
    }

    /// The drawn bars only have the look of the simple style. The page of the interface, where the user changes the
    /// style, then keeps the window for itself.
    pub(super) fn stop_drawing_bars(&mut self) {
        let Some(native) = self.native.take() else {
            return;
        };
        self.options.is_native = false;
        self.window.stop_timer(HELPER_TIMER);
        if native.helper.is_waiting {
            self.listen_to_interface();
        } else if self.interface.is_none() && !native.helper.is_coming && self.engine.is_ready() {
            self.create_interface();
        }
        self.place_views();
    }

    pub(super) fn close_helper(&mut self) {
        self.window.stop_timer(HELPER_TIMER);
        let is_needed = self.needs_helper();
        let Some(native) = &mut self.native else {
            return;
        };
        native.helper.is_ending = false;
        if is_needed || self.interface.is_none() {
            return;
        }
        native.helper.reset();
        self.interface = None;
        if !self.outbox.ready {
            // Nobody saw it: the user is still busy in the bars.
            return;
        }
        self.outbox.reset();
        self.layout.is_typing = false;
        self.follow_bars();
        self.focus_view();
    }

    /// The page listens: it opens what the user asked for meanwhile.
    pub(super) fn helper_ready(&mut self) {
        if let Some(native) = &self.native {
            native.bars.change(|interface| {
                interface.stop_typing();
                interface.close_find();
                interface.close_menu();
                interface.close_panels();
            });
        }
        let Some(native) = &mut self.native else {
            return;
        };
        native.helper.is_coming = false;
        let messages = native.helper.take_messages();
        for message in &messages {
            self.send(message);
        }
        if messages.iter().any(|message| message["type"] == "open")
            && let Some(interface) = &self.interface
        {
            interface.focus();
        }
    }
}
