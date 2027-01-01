//! What a shortcut or a button does.

use super::{App, shortcuts::Action};
use crate::engine::view::View;

impl App {
    pub(super) fn run_action(&mut self, action: Action) {
        // The engine does not say that the user is behind these navigations.
        if let Action::Reload | Action::Back | Action::Forward = action
            && let Some(id) = self.tabs.active_id()
        {
            self.questions.sign_ins.forget(id);
        }
        match action {
            Action::NewTab => self.new_tab(),
            Action::CloseTab => {
                if let Some(id) = self.tabs.active_id() {
                    self.ask_to_close(id);
                }
            }
            Action::ReopenTab => self.reopen_tab(),
            Action::NextTab | Action::PreviousTab => {
                let offset = if action == Action::NextTab { 1 } else { -1 };
                if let Some(id) = self.tabs.neighbour(offset) {
                    self.select_tab(id);
                }
            }
            Action::SelectTab(position) => {
                if let Some(id) = self.tabs.at_shortcut(position) {
                    self.select_tab(id);
                }
            }
            Action::FocusAddress => self.focus_address(),
            Action::Palette => self.open_panel("palette"),
            Action::Reload => self.reload(),
            Action::Stop => self.stop(),
            Action::Back => self.back(),
            Action::Forward => self.forward(),
            Action::Find => {
                if self.tabs.active().is_some_and(|tab| tab.shows_page()) {
                    self.open_panel("find");
                }
            }
            Action::FindNext => self.find_next(false),
            Action::FindPrevious => self.find_next(true),
            Action::ZoomIn | Action::ZoomOut | Action::ZoomReset => self.zoom(action),
            Action::Fullscreen => self.toggle_fullscreen(),
            Action::Veil => self.toggle_veil(),
            Action::Quit => self.request_exit(),
            Action::Read => self.toggle_reading(),
            Action::Bookmark => self.ask_for_bookmark(),
            Action::Bubble => self.open_bubble(),
            Action::Group => self.turn_group(),
            Action::CutWire => self.cut_wire(),
            Action::Downloads => self.open_panel("downloads"),
            Action::Settings => self.open_settings(),
            Action::Capture => self.capture_page(),
            Action::Print => self.on_page(View::print),
            Action::DevTools => {
                // What is typed in them can change the page.
                self.cut_wire();
                self.on_page(View::open_dev_tools);
            }
        }
    }

    pub(super) fn find_next(&mut self, backwards: bool) {
        self.on_page(|view| {
            if let Some(finder) = view.finder() {
                let _ = finder.next(backwards);
            }
        });
    }
}
