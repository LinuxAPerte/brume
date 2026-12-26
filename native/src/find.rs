//! The search in the page. Its bar takes its own space, so that it hides nothing, also in full screen.

use serde_json::json;

use crate::{interface::Interface, scene::Id, typing::FieldKey};

#[derive(Debug, Clone, Default)]
pub struct Find {
    pub term: String,
    pub match_case: bool,
    /// The keyboard is in the field.
    pub is_writing: bool,
}

impl Interface {
    /// Opens the bar, or goes back to its field.
    pub fn open_find(&mut self) {
        self.close_menu();
        self.close_panels();
        self.view.typing = None;
        self.typings += 1;
        self.view.find.get_or_insert_default().is_writing = true;
    }

    /// The page keeps nothing of the search.
    pub fn close_find(&mut self) {
        if self.view.find.take().is_some() {
            self.send(json!({ "cmd": "find-stop" }));
        }
    }

    fn search(&mut self) {
        if let Some(find) = &self.view.find {
            let request = json!({ "cmd": "find", "term": find.term, "matchCase": find.match_case });
            self.send(request);
        }
    }

    pub(crate) fn find_typed(&mut self, text: &str) {
        if let Some(find) = &mut self.view.find {
            text.clone_into(&mut find.term);
            self.view.last_gesture = self.view.now;
            self.search();
        }
    }

    pub(crate) fn find_key(&mut self, key: FieldKey) -> bool {
        match key {
            FieldKey::Up | FieldKey::Down | FieldKey::Next | FieldKey::Previous => return false,
            FieldKey::Enter { shift, .. } => self.find_next(shift),
            FieldKey::Escape => self.close_find(),
        }
        true
    }

    fn find_next(&mut self, backwards: bool) {
        if self
            .view
            .find
            .as_ref()
            .is_some_and(|find| !find.term.is_empty())
        {
            self.send(json!({ "cmd": "find-next", "backwards": backwards }));
        }
    }

    pub(crate) fn use_find(&mut self, id: Id) {
        match id {
            Id::FindPrevious => self.find_next(true),
            Id::FindNext => self.find_next(false),
            Id::FindCase => {
                if let Some(find) = &mut self.view.find {
                    find.match_case = !find.match_case;
                }
                self.search();
            }
            Id::CloseFind => self.close_find(),
            _ => self.open_find(),
        }
    }
}
