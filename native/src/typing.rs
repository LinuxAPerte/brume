//! An address being typed. The field itself belongs to the system, which knows the keyboards, the selection and the
//! clipboard: it is over the bars while it is used, and this module follows what is written in it.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    bars,
    bookmark::Entry,
    brush,
    geometry::{Rect, Units},
    interface::Interface,
    pen, question,
    scene::Id,
    suggest::{self, Run},
};

/// A page imported from another browser.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Visited {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, Default)]
pub struct Typing {
    /// What the user wrote. `None` while the address of the page is still there.
    pub text: Option<String>,
    /// What the browser says of the text: the address that it is.
    pub address: Option<String>,
    /// It holds a password.
    pub is_refused: bool,
    /// The line of the list that Enter opens.
    pub current: usize,
    pub history: Vec<Visited>,
    /// What holds the field: the address bar, or the page of a new tab.
    pub place: Option<Id>,
}

/// Where the system puts its field, and what is in it at first.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// In pixels of the screen.
    pub area: Rect,
    /// Read aloud.
    pub name: String,
    pub text: String,
    /// Shown while the field is empty.
    pub hint: String,
    /// Nobody must read it on the screen.
    pub is_secret: bool,
    /// On the page, not on the bars.
    pub is_above_page: bool,
    /// Changes when the text must be written again in the field.
    pub turn: u32,
    /// Size of the letters, in the same pixels.
    pub size: f64,
    pub weight: u16,
    pub ink: u32,
    pub hint_ink: u32,
    pub behind: u32,
    /// The letters are those of the system.
    pub is_of_system: bool,
}

/// A key that the field gives to the bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKey {
    Up,
    Down,
    /// Tab, alone and with Shift.
    Next,
    Previous,
    /// With what is held: Ctrl opens behind, Alt in another tab.
    Enter {
        control: bool,
        alt: bool,
        shift: bool,
    },
    Escape,
}

/// Where the letters of a field without any border go.
pub fn beside(field: Rect, units: Units) -> Rect {
    let side = units.pixels(6.0);
    Rect::new(
        field.left + side,
        field.top,
        field.right - side,
        field.bottom,
    )
}

fn open(address: &str, control: bool, alt: bool) -> Value {
    json!({ "cmd": "navigate", "input": address, "newTab": alt || control, "background": control })
}

impl Interface {
    /// The user goes to the address bar.
    pub fn start_typing(&mut self) {
        self.stop_typing();
        self.typings += 1;
        self.close_menu();
        self.close_panels();
        self.view.typing = Some(Typing::default());
    }

    /// The field is gone, or lost the keyboard.
    pub fn stop_typing(&mut self) {
        self.view.typing = None;
        if let Some(find) = &mut self.view.find {
            find.is_writing = false;
        }
        if let Some(asking) = &mut self.view.asking {
            asking.writing = None;
        }
        if let Some(form) = &mut self.view.form {
            form.writing = None;
            form.folders = None;
        }
        // Without its field, nothing is left to do in it.
        self.view.palette = None;
    }

    /// The user goes to another tab, or closes this one: what they were doing in the bars ends.
    pub fn leave_all(&mut self) {
        self.stop_typing();
        self.close_menu();
        self.close_find();
        self.close_panels();
    }

    /// The user writes somewhere in the bars.
    pub(crate) fn is_writing(&self) -> bool {
        let view = &self.view;
        view.typing.is_some()
            || view.palette.is_some()
            || view.find.as_ref().is_some_and(|find| find.is_writing)
            || view
                .form
                .as_ref()
                .is_some_and(|form| form.writing.is_some())
            || (view.asking.as_ref())
                .is_some_and(|asking| asking.writing.is_some() && !asking.is_answered)
    }

    /// What the user was writing in went away with the page or the tab that it was for. The end of the word, which can be a
    /// password, must not go to the page that comes instead. Returns true when there is something to draw again.
    pub(crate) fn hold_lost_keyboard(&mut self, was_writing: bool) -> bool {
        let is_held = was_writing && !self.is_writing() && !self.has_keyboard();
        self.view.is_held |= is_held;
        is_held
    }

    /// What held the field gave its place to something else: a page that arrived in the new tab, the full screen. The
    /// keyboard is then for the page, unless the user has already written something, or another tab came to the front: the
    /// address bar goes on with it. Returns true when there is something to draw again.
    pub(crate) fn leave_lost_field(&mut self) -> bool {
        let is_other_tab = self.view.follows_tab;
        let Some(typing) = &mut self.view.typing else {
            return false;
        };
        let mut places = [Id::Address, Id::Search].into_iter();
        let place = places.find(|&id| self.scene.part(id).is_some());
        if is_other_tab && typing.text.is_none() {
            // The address of the page that is now in front.
            self.typings += 1;
        }
        if place.is_some() && (typing.place.is_none() || typing.place == place) {
            typing.place = place;
            return false;
        }
        if place == Some(Id::Address) && (typing.text.is_some() || is_other_tab) {
            typing.place = place;
            return false;
        }
        self.stop_typing();
        if is_other_tab {
            self.view.is_held = true;
            return true;
        }
        self.send(json!({ "cmd": "focus-page" }));
        true
    }

    /// Where the system lets the user write, if they do.
    pub fn field(&self) -> Option<Field> {
        if self.view.typing.is_none() {
            return self.field_above().or_else(|| self.field_of_find());
        }
        let page = self.state.page.as_ref();
        let address = self.scene.part(Id::Address);
        let is_search = address.is_none();
        let part = address.or_else(|| self.scene.part(Id::Search))?;
        let all = part.area;
        let colors = self.colors();
        let is_simple = self.state.settings.is_simple();
        Some(Field {
            area: beside(all, self.units),
            name: part.name.clone(),
            text: page
                .filter(|_| !is_search)
                .map(|page| page.url.clone())
                .unwrap_or_default(),
            hint: self.texts().get("address.placeholder"),
            is_secret: false,
            is_above_page: false,
            turn: self.typings,
            size: match (is_simple, is_search) {
                (true, true) => bars::simple::newtab::SEARCH_SIZE,
                (true, false) => brush::SIZE,
                (false, true) => bars::SEARCH_SIZE,
                (false, false) => pen::SIZE,
            } * self.units.scale,
            weight: colors.weight,
            ink: colors.ink,
            hint_ink: colors.ink_soft,
            behind: if is_simple && !is_search {
                colors.surface
            } else {
                colors.inside
            },
            is_of_system: is_simple,
        })
    }

    fn field_of_palette(&self) -> Option<Field> {
        let palette = self.view.palette.as_ref()?;
        let part = self.panel.scene.part(Id::Palette)?;
        let colors = self.colors();
        Some(Field {
            area: beside(part.area, self.units),
            name: part.name.clone(),
            text: palette.text.clone(),
            hint: self.texts().get("palette.placeholder"),
            is_secret: false,
            is_above_page: true,
            turn: self.typings,
            size: if self.state.settings.is_simple() {
                bars::palette::SMOOTH_LETTERS
            } else {
                bars::palette::LETTERS
            } * self.units.scale,
            weight: colors.weight,
            ink: colors.ink,
            hint_ink: colors.ink_soft,
            behind: colors.raised,
            is_of_system: self.state.settings.is_simple(),
        })
    }

    /// The one of the palette, of the form of a bookmark, or of a question.
    fn field_above(&self) -> Option<Field> {
        if self.view.palette.is_some() {
            return self.field_of_palette();
        }
        let (id, text, hint) = if let Some(form) = &self.view.form {
            let entry = form.writing?;
            let hint = match entry {
                Entry::Folder => self.texts().get("bookmark.no-folder"),
                _ => String::new(),
            };
            (Id::Entry(entry), form.text(entry), hint)
        } else {
            let asking = self.view.asking.as_ref()?;
            let id = asking.writing?;
            (id, asking.text_of(id), String::new())
        };
        let part = self.panel.scene.part(id)?;
        let colors = self.colors();
        Some(Field {
            area: question::inside(part.area, self.units),
            name: part.name.clone(),
            text: text.to_owned(),
            hint,
            is_secret: id == Id::Password,
            is_above_page: true,
            turn: self.typings,
            size: pen::SIZE * self.units.scale,
            weight: colors.weight,
            ink: colors.ink,
            hint_ink: colors.ink_soft,
            behind: colors.surface,
            is_of_system: self.state.settings.is_simple(),
        })
    }

    fn field_of_find(&self) -> Option<Field> {
        let find = self.view.find.as_ref().filter(|find| find.is_writing)?;
        let part = self.scene.part(Id::Find)?;
        let all = part.area;
        let side = self.units.pixels(8.0);
        let edge = 2 * self.units.cell;
        let colors = self.colors();
        Some(Field {
            area: Rect::new(
                all.left + side,
                all.top + edge,
                all.right - side,
                all.bottom - edge,
            ),
            name: part.name.clone(),
            text: find.term.clone(),
            hint: self.texts().get("find.title"),
            is_secret: false,
            is_above_page: false,
            turn: self.typings,
            size: pen::SIZE * self.units.scale,
            weight: colors.weight,
            ink: colors.ink,
            hint_ink: colors.ink_soft,
            behind: colors.surface,
            is_of_system: self.state.settings.is_simple(),
        })
    }

    /// The text in the field changed.
    pub fn typed(&mut self, text: &str) {
        let Some(typing) = &mut self.view.typing else {
            return if self.view.palette.is_some() {
                self.palette_typed(text);
            } else if self.view.form.is_some() {
                self.form_typed(text);
            } else if self.has_question() {
                self.question_typed(text);
            } else {
                self.find_typed(text);
            };
        };
        self.view.last_gesture = self.view.now;
        typing.text = Some(text.to_owned());
        typing.address = None;
        typing.is_refused = false;
        typing.current = 0;
        if text.trim().is_empty() {
            return;
        }
        self.send(json!({ "cmd": "guess", "input": text }));
        if self.state.has_history {
            self.send(json!({ "cmd": "search-history", "text": text }));
        }
    }

    /// An answer of the browser about the text. The ones that come too late are left out.
    pub fn answered(&mut self, message: &Value) {
        if message["type"] == "toast" {
            return self.show_toast(message);
        }
        if message["type"] == "probe" {
            return self.follow_probe(message);
        }
        let Some(typing) = &mut self.view.typing else {
            return;
        };
        let is_current = |key: &str| message[key].as_str() == typing.text.as_deref();
        match message["type"].as_str() {
            Some("guess") if is_current("input") => {
                typing.address = message["address"].as_str().map(str::to_owned);
                typing.is_refused = message["isRefused"] == true;
            }
            Some("history") if is_current("text") => {
                typing.history =
                    serde_json::from_value(message["pages"].clone()).unwrap_or_default();
            }
            _ => {}
        }
    }

    /// Returns false when the field keeps the key.
    pub fn field_key(&mut self, key: FieldKey, text: &str) -> bool {
        let Some(typing) = &self.view.typing else {
            return if self.view.palette.is_some() {
                self.palette_key(key)
            } else if self.view.form.is_some() {
                self.form_field_key(key)
            } else if self.has_question() {
                self.written_key(key)
            } else {
                self.view.find.is_some() && self.find_key(key)
            };
        };
        let results = suggest::results(&self.state, typing, self.texts());
        let (count, current) = (results.len(), typing.current);
        let chosen = results.get(current).map(|found| found.run.clone());
        let is_changed = typing.text.is_some();
        match key {
            FieldKey::Up | FieldKey::Down if count > 0 => {
                let step = if key == FieldKey::Down { 1 } else { count - 1 };
                if let Some(typing) = &mut self.view.typing {
                    typing.current = (current + step) % count;
                }
            }
            FieldKey::Up | FieldKey::Down | FieldKey::Next | FieldKey::Previous => return false,
            FieldKey::Enter { control, alt, .. } => {
                let run = chosen.or_else(|| {
                    let text = text.trim();
                    (!text.is_empty()).then(|| Run::Open(text.to_owned()))
                });
                if let Some(run) = run {
                    self.open_found(run, control, alt);
                }
            }
            // The first time, the address of the page comes back.
            FieldKey::Escape if is_changed => self.start_typing(),
            FieldKey::Escape => {
                self.stop_typing();
                self.send(json!({ "cmd": "focus-page" }));
            }
        }
        true
    }

    /// The mouse chose a line.
    pub(crate) fn choose(&mut self, index: usize) {
        let run = self.view.typing.as_ref().and_then(|typing| {
            let results = suggest::results(&self.state, typing, self.texts());
            Some(results.get(index)?.run.clone())
        });
        if let Some(run) = run {
            self.open_found(run, false, false);
        }
    }

    /// Opens a line of the list.
    pub(crate) fn open_found(&mut self, run: Run, control: bool, alt: bool) {
        self.stop_typing();
        self.send(match run {
            Run::OpenGroup(id) => return self.open_group(id),
            Run::Open(address) => open(&address, control, alt),
            Run::SelectTab(id) => json!({ "cmd": "select-tab", "id": id }),
            Run::Command(command) => command,
        });
    }
}
