//! Dialog boxes of the pages.

use super::{App, navigation::CLOSE_TIMER, questions::origin_of, state::cut, tab::TabId};
use crate::engine::{
    dialogs::{DialogKind, ScriptDialog},
    view::View,
};

/// Time left to a page to say whether its tab can be closed.
const CLOSE_TIMEOUT: u32 = 1000;

impl App {
    pub(super) fn open_dialog(&mut self, id: TabId, dialog: ScriptDialog) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        let page = tab.view.as_ref().and_then(View::url).unwrap_or_default();
        let is_refused = tab.is_silenced || !is_of_page(&dialog.address, &page);
        let is_from_page = !matches!(dialog.kind, DialogKind::Leave | DialogKind::Resend);
        if is_refused && is_from_page {
            return;
        }
        tab.dialog_count += 1;
        let is_leaving = dialog.kind == DialogKind::Leave;
        tab.dialog = Some(dialog);
        if tab.is_closing && is_leaving {
            self.bring_tab(id);
        }
    }

    /// The second click of a hand that goes fast is for the question before this one, which may send a payment again.
    pub(super) fn is_dialog_on_screen(&self, id: Option<u32>) -> bool {
        let tab = self.tabs.active();
        id.is_none_or(|id| tab.is_some_and(|tab| tab.dialog_count == id))
    }

    /// Answers the dialog of the page on screen. `silence` refuses the next ones of this page.
    pub(super) fn answer_dialog(&mut self, accept: bool, text: &str, silence: bool) {
        let Some(tab) = self.tabs.active_mut() else {
            return;
        };
        let Some(dialog) = tab.dialog.take() else {
            return;
        };
        if let (true, DialogKind::Prompt, Some(bubble)) = (accept, dialog.kind, &tab.bubble) {
            bubble.wire.cut();
        }
        tab.is_silenced |= silence;
        if accept {
            // The interface only received the beginning of a long text.
            let is_unchanged = text == cut(&dialog.default_text);
            let text = if is_unchanged {
                dialog.default_text.clone()
            } else {
                text.to_owned()
            };
            dialog.accept(&text);
        } else if dialog.kind == DialogKind::Leave {
            drop(dialog);
            tab.way = None;
            if !std::mem::take(&mut tab.is_closing) {
                self.stay_on_page();
            }
        } else if dialog.kind == DialogKind::Resend && tab.loading {
            // Nothing else would tell the tab that its page does not come.
            let id = tab.id;
            drop(dialog);
            self.leave_empty_tab(id);
        }
        self.focus_view();
    }

    /// Closes a tab, unless its page has unsaved changes and the user wants to stay. Asking twice
    /// closes it at once.
    pub(super) fn ask_to_close(&mut self, id: TabId) {
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.way = None;
        }
        if self.tabs.active_id() == Some(id) {
            self.leave_bars();
        }
        self.ask_to_leave(id);
    }

    pub(super) fn ask_to_leave(&mut self, id: TabId) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        let can_ask = tab.shows_page() && !tab.is_closing && tab.dialog.is_none();
        let asked = can_ask && tab.view.as_ref().map(View::ask_to_close) == Some(Ok(()));
        if asked {
            tab.is_closing = true;
            self.window
                .set_timer(CLOSE_TIMER | id as usize, CLOSE_TIMEOUT);
        } else {
            self.page_left(id);
        }
    }

    /// Nothing in the page prevents from leaving it any more.
    pub(super) fn page_left(&mut self, id: TabId) {
        match self.tabs.get_mut(id).and_then(|tab| tab.way.take()) {
            Some((visits, step)) => self.open_visit(id, visits, step),
            None => self.close_tab(id),
        }
    }

    /// The page did not answer in time.
    pub(super) fn close_silent_tab(&mut self, id: TabId) {
        let is_silent = |tab: &super::tab::Tab| tab.is_closing && tab.dialog.is_none();
        if self.tabs.get(id).is_some_and(is_silent) {
            self.page_left(id);
        }
    }
}

/// The engine of Windows can name a frame. Its message would be above the page, which is the one that the user looks at.
fn is_of_page(asking: &str, page: &str) -> bool {
    asking == page || origin_of(asking).is_some_and(|origin| origin_of(page) == Some(origin))
}

#[cfg(test)]
mod tests {
    use super::is_of_page;

    #[test]
    fn a_frame_of_another_site_has_no_message() {
        let page = "https://bank.example/accounts?a=1#top";
        for own in [page, "https://bank.example/help"] {
            assert!(is_of_page(own, page), "{own}");
        }
        for other in [
            "https://ads.example/",
            "https://ads.bank.example/",
            "http://bank.example/",
            "https://bank.example:8443/",
            "about:blank",
            "about:srcdoc",
            "data:text/html,a",
            "",
        ] {
            assert!(!is_of_page(other, page), "{other}");
        }
        // A window that a page has opened and filled by itself.
        assert!(is_of_page("about:blank", "about:blank"));
    }
}
