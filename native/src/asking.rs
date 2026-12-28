//! The question on the screen: when it comes, what the user writes in it, and what they answer.

use std::fmt;

use serde_json::{Value, json};

use crate::{
    guard::{Answer, Hand},
    interface::Interface,
    menu::MenuKey,
    question::{Question, sheet},
    scene::Id,
    typing::FieldKey,
};

/// Nothing can print it by mistake.
#[derive(Default)]
struct Secret(String);

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a secret")
    }
}

/// The question on the screen.
#[derive(Debug)]
pub struct Asking {
    pub question: Question,
    /// What Enter uses.
    pub current: Option<Id>,
    pub is_checked: bool,
    /// What the user wrote.
    pub written: String,
    password: Secret,
    /// The field that has the keyboard.
    pub writing: Option<Id>,
    /// Nothing of it must be kept.
    pub is_answered: bool,
    /// What became of the last yes. The user sees why nothing happened.
    pub refusal: Answer,
    /// Lines of the message that are above.
    pub scroll: f64,
}

impl Asking {
    pub fn text_of(&self, field: Id) -> &str {
        if field == Id::Password {
            &self.password.0
        } else {
            &self.written
        }
    }
}

impl Interface {
    /// A question is on the screen.
    pub const fn has_question(&self) -> bool {
        self.view.asking.is_some()
    }

    /// The page of the interface is above the bars, and asks the questions meanwhile. Nothing moves under it.
    pub fn set_covered(&mut self, is_covered: bool) {
        self.is_covered = is_covered;
    }

    /// Shows the question of the page in front. It waits for the end of what the user was doing in the bars. When that went
    /// away by itself, the user still writes, and does not see the question yet: it does not take the keyboard. A page would
    /// receive the end of a password, that Enter gives.
    pub(crate) fn follow_question(&mut self, was_writing: bool) {
        let now = self.view.now;
        if matches!(self.state.question, Some(Question::Leaving { .. })) && !self.is_covered {
            // The user closes the window: nothing else is of use any more.
            self.stop_typing();
            self.close_menu();
            self.close_panels();
        }
        let is_free = !self.is_busy() && !self.is_covered;
        let asked = self.state.question.as_ref();
        let asked = asked.filter(|question| is_free && question.is_drawn());
        let shown = self.view.asking.as_ref().map(|asking| &asking.question);
        if shown == asked {
            return;
        }
        // The user closes the window, and waits for that one.
        let is_awaited = matches!(asked, Some(Question::Leaving { .. }));
        let mut is_held = (was_writing || self.view.is_held) && !is_awaited;
        let had_question = self.has_question();
        let asked = asked.cloned();
        // What the user wrote waits for the end of what hides the question.
        if let Some(mut former) = self.view.asking.take() {
            former.password = Secret::default();
            self.view.hidden_question = (!former.is_answered).then_some(former);
        }
        self.view.asking = asked.map(|question| {
            let former = self.view.hidden_question.take();
            let former = former.filter(|former| former.question == question);
            // The user was writing for this one.
            is_held &= former.is_none();
            let (written, is_checked) = former.map_or_else(
                || (question.text().unwrap_or_default().to_owned(), false),
                |former| (former.written, former.is_checked),
            );
            Asking {
                current: question.first().filter(|_| !is_held),
                writing: question.text().map(|_| Id::Written).filter(|_| !is_held),
                question,
                is_checked,
                written,
                password: Secret::default(),
                is_answered: false,
                refusal: Answer::Yes,
                scroll: 0.0,
            }
        });
        if self
            .view
            .asking
            .as_ref()
            .is_some_and(|asking| asking.writing.is_some())
        {
            self.typings += 1;
        }
        if self.has_question() {
            self.view.question_turn += 1;
            self.view.last_gesture = now;
            self.view.is_held = is_held;
            // What was closed gave the keyboard to the page: the question takes it.
            self.requests
                .retain(|request| request["cmd"] != "focus-page");
        } else if had_question && is_free && !is_held {
            self.send(json!({ "cmd": "focus-page" }));
        }
    }

    /// What a button does, with the mouse, the keyboard or a screen reader.
    pub(crate) fn answer_question(&mut self, id: Id) {
        let Some(asking) = &mut self.view.asking else {
            return;
        };
        if id == Id::Remember {
            asking.is_checked = !asking.is_checked;
            return;
        }
        if matches!(id, Id::Written | Id::Password) {
            return self.write_in(id);
        }
        let is_empty = asking.written.is_empty() && asking.password.0.is_empty();
        if matches!(asking.question, Question::SignIn { .. }) && id == Id::Agree && is_empty {
            return self.write_in(Id::Written);
        }
        asking.is_answered = true;
        // The same page can ask the same thing at once.
        self.view.question_turn += 1;
        let command = answer(asking, id != Id::Refuse);
        self.send(command);
    }

    /// The keyboard goes to this field.
    fn write_in(&mut self, field: Id) {
        if let Some(asking) = &mut self.view.asking {
            asking.current = Some(field);
            asking.writing = Some(field);
            self.typings += 1;
        }
    }

    pub(crate) fn question_typed(&mut self, text: &str) {
        self.view.last_gesture = self.view.now;
        if let Some(asking) = &mut self.view.asking {
            let written = match asking.writing {
                Some(Id::Password) => &mut asking.password.0,
                _ => &mut asking.written,
            };
            text.clone_into(written);
        }
    }

    /// The keys that the field does not keep.
    pub(crate) fn written_key(&mut self, key: FieldKey) -> bool {
        match key {
            FieldKey::Up | FieldKey::Down => return false,
            FieldKey::Next => self.question_key(MenuKey::Next),
            FieldKey::Previous => self.question_key(MenuKey::Previous),
            FieldKey::Enter { .. } => self.answer_question(Id::Agree),
            FieldKey::Escape => self.dismiss_question(),
        }
        true
    }

    /// The user closes it without an answer: nothing is given, and nothing is remembered.
    fn dismiss_question(&mut self) {
        let Some(asking) = &mut self.view.asking else {
            return;
        };
        asking.is_answered = true;
        let command = match &asking.question {
            Question::Permission { id, .. } => json!({ "cmd": "dismiss-permission", "id": id }),
            _ => answer(asking, false),
        };
        self.send(command);
    }

    /// What the user presses while a question has the keyboard.
    pub(crate) fn question_key(&mut self, key: MenuKey) {
        self.view.last_gesture = self.view.now;
        if self.view.is_held {
            // Tab is also between a name and its password, which the user can look for as long as they want. Escape says that
            // they have seen the question, and the next keys are for it.
            self.view.question_turn += 1;
            self.view.is_held = key != MenuKey::Close;
            return;
        }
        let texts = self.texts();
        let Some(asking) = &mut self.view.asking else {
            return;
        };
        let stops = sheet(&asking.question, texts).stops();
        let count = stops.len();
        let rank = asking
            .current
            .and_then(|current| stops.iter().position(|&id| id == current));
        let next = match key {
            MenuKey::Close => return self.dismiss_question(),
            MenuKey::Enter => {
                let current = asking.current;
                if let Some(current) = current.filter(|&id| self.may_press(id, Hand::Still)) {
                    self.answer_question(current);
                }
                return;
            }
            MenuKey::Right | MenuKey::Left => return,
            // The user is writing: what comes next is not an answer either.
            MenuKey::Letter(_) => {
                self.view.question_turn += 1;
                return;
            }
            MenuKey::First => 0,
            MenuKey::Last => count - 1,
            MenuKey::Down | MenuKey::Next => rank.map_or(0, |rank| (rank + 1) % count),
            MenuKey::Up | MenuKey::Previous => {
                rank.map_or(count - 1, |rank| (rank + count - 1) % count)
            }
        };
        asking.current = Some(stops[next]);
        asking.writing = None;
        if matches!(stops[next], Id::Written | Id::Password) {
            self.write_in(stops[next]);
        }
    }

    /// Gives a key to what has the keyboard. Returns false when nothing here wants it.
    pub fn key(&mut self, key: MenuKey) -> bool {
        if self.has_menu() {
            self.menu_key(key);
        } else if self.view.list.is_some() {
            self.list_key(key);
        } else if self.view.form.is_some() {
            self.form_key(key);
        } else if self.view.site.is_some() {
            self.site_key(key);
        } else if self.view.accounts.is_some() {
            self.accounts_key(key);
        } else if self.view.mullvad.is_some() {
            self.mullvad_key(key);
        } else if self.view.palette.is_some() {
            // Its field has the keyboard: this is for the moment before that.
            if key == MenuKey::Close {
                self.leave_panel();
            }
        } else if self.has_question() {
            self.question_key(key);
        } else if self.view.is_held {
            if key == MenuKey::Close {
                self.leave_panel();
            }
        } else {
            return false;
        }
        true
    }
}

fn answer(asking: &Asking, accept: bool) -> Value {
    match &asking.question {
        Question::Permission { id, .. } => json!({
            "cmd": "answer-permission", "id": id, "allow": accept, "remember": asking.is_checked,
        }),
        Question::Outside { id, .. } => {
            json!({ "cmd": "answer-outside", "id": id, "accept": accept })
        }
        Question::Leaving { .. } => json!({ "cmd": "answer-leaving", "leave": accept }),
        Question::SignIn { id, .. } => {
            let credentials =
                accept.then(|| json!({ "user": asking.written, "password": asking.password.0 }));
            json!({ "cmd": "answer-sign-in", "id": id, "credentials": credentials })
        }
        Question::Dialog { id, .. } => json!({
            "cmd": "answer-dialog", "id": id, "accept": accept, "text": asking.written, "silence": asking.is_checked,
        }),
        // It is never drawn.
        Question::Other => Value::Null,
    }
}
