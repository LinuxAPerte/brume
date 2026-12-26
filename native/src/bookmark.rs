//! The form that adds a bookmark or changes one: what is written in it, its keyboard, and what its buttons ask.
//! `ui/bookmark.js` is the same form in the web interface. `bars/bookmark.rs` draws it.

use serde_json::{Value, json};
use url::Url;

use crate::{
    interface::Interface,
    menu::MenuKey,
    paste::straight,
    scene::Id,
    state::{Kind, State},
    typing::FieldKey,
};

/// A line where the user writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Entry {
    Title,
    Address,
    Folder,
}

/// What the form is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Subject {
    /// The bookmark that it changes. Without one, it adds the page.
    pub known: Option<u32>,
    /// The address that it adds. Nothing for a bookmark: its own can change.
    page: String,
    pub texts: [String; 3],
}

impl Subject {
    /// `chosen` is a bookmark of a list. Without one, the form is about the page in front.
    pub fn of(state: &State, chosen: Option<u32>) -> Option<Self> {
        let page = state.page.as_ref();
        let page = page.filter(|page| page.kind == Kind::Page);
        let id = chosen.or_else(|| page.and_then(|page| page.bookmark));
        let known = state.bookmarks.iter().find(|known| Some(known.id) == id);
        if let Some(known) = known {
            return Some(Self {
                known: id,
                page: String::new(),
                texts: [
                    straight(&known.title),
                    readable(&known.url),
                    known.folder.clone(),
                ],
            });
        }
        let page = page?;
        let title = straight(&page.title);
        let title = if title.is_empty() {
            page.url.clone()
        } else {
            title
        };
        Some(Self {
            known: None,
            page: page.url.clone(),
            texts: [title, readable(&page.url), String::new()],
        })
    }

    fn is_same(&self, other: &Self) -> bool {
        (self.known, &self.page) == (other.known, &other.page)
    }
}

/// An address holds no sign that turns the text around, once it is written as the network does.
fn readable(address: &str) -> String {
    if straight(address) == address {
        return address.to_owned();
    }
    Url::parse(address).map_or_else(|_| straight(address), Into::into)
}

/// The folders that exist, in the order of the bookmarks.
fn folders(state: &State) -> Vec<&str> {
    let mut names: Vec<&str> = Vec::new();
    for bookmark in &state.bookmarks {
        let name = bookmark.folder.as_str();
        if !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// The list of the folders, under their field.
#[derive(Debug, Default)]
pub struct Folders {
    /// What the user wrote chooses the folders of the list. Before that, they are all there.
    is_chosen_by_text: bool,
    /// The one that Enter takes.
    pub current: Option<usize>,
    pub scroll: f64,
    /// The keyboard moved: its line must be in sight.
    pub is_followed: bool,
}

#[derive(Debug)]
pub struct Form {
    /// The bookmark that was chosen in a list. Its star is not on the screen.
    pub chosen: Option<u32>,
    pub(crate) subject: Subject,
    /// What Tab reached.
    pub current: Id,
    /// The field that has the keyboard.
    pub writing: Option<Entry>,
    pub folders: Option<Folders>,
    /// This field cannot stay empty.
    pub missing: Option<Entry>,
}

impl Form {
    fn new(chosen: Option<u32>, subject: Subject) -> Self {
        Self {
            chosen,
            subject,
            current: Id::Entry(Entry::Title),
            writing: Some(Entry::Title),
            folders: None,
            missing: None,
        }
    }

    pub fn text(&self, entry: Entry) -> &str {
        &self.subject.texts[entry as usize]
    }

    /// The folders of the open list.
    pub fn offered<'a>(&self, state: &'a State) -> Vec<&'a str> {
        let Some(list) = &self.folders else {
            return Vec::new();
        };
        let mut names = folders(state);
        if list.is_chosen_by_text {
            let written = self.text(Entry::Folder);
            let start = written.to_lowercase();
            names.retain(|name| name.to_lowercase().contains(&start));
            if names == [written] {
                names.clear();
            }
        }
        names
    }

    fn stops(&self) -> Vec<Id> {
        let fields = [Entry::Title, Entry::Address, Entry::Folder].map(Id::Entry);
        let remove = self.subject.known.map(|_| Id::RemoveBookmark);
        let ends = [Id::LeaveForm, Id::SaveBookmark];
        fields.into_iter().chain(remove).chain(ends).collect()
    }
}

/// Whether there is a folder to choose.
pub(crate) fn has_folders(state: &State) -> bool {
    state
        .bookmarks
        .iter()
        .any(|bookmark| !bookmark.folder.is_empty())
}

impl Interface {
    /// Opens the form, or closes it. `chosen` is a bookmark of a list. On a page that cannot be kept, nothing opens.
    pub fn toggle_form(&mut self, chosen: Option<u32>) {
        if self.view.form.is_some() {
            return self.leave_panel();
        }
        let Some(subject) = Subject::of(&self.state, chosen) else {
            return;
        };
        self.stop_typing();
        self.close_menu();
        self.close_panels();
        self.view.last_gesture = self.view.now;
        self.view.form = Some(Form::new(chosen, subject));
        self.typings += 1;
    }

    /// The page can change while the form is open: it is then about the new one.
    pub(crate) fn follow_form(&mut self) {
        let Some(form) = &mut self.view.form else {
            return;
        };
        let count = form.offered(&self.state).len();
        if let Some(list) = &mut form.folders {
            list.current = list.current.filter(|&current| current < count);
        }
        match Subject::of(&self.state, form.chosen) {
            None => self.leave_panel(),
            Some(subject) if !subject.is_same(&form.subject) => {
                *form = Form::new(form.chosen, subject);
                self.typings += 1;
            }
            Some(_) => {}
        }
    }

    /// The keyboard goes to this field.
    fn write_entry(&mut self, entry: Entry) {
        if let Some(form) = &mut self.view.form {
            form.current = Id::Entry(entry);
            form.writing = Some(entry);
            form.folders = None;
            self.typings += 1;
        }
    }

    pub(crate) fn form_typed(&mut self, text: &str) {
        self.view.last_gesture = self.view.now;
        let Some(form) = &mut self.view.form else {
            return;
        };
        let Some(entry) = form.writing else {
            return;
        };
        text.clone_into(&mut form.subject.texts[entry as usize]);
        form.missing = None;
        form.folders = (entry == Entry::Folder).then(|| Folders {
            is_chosen_by_text: true,
            ..Folders::default()
        });
    }

    /// Returns false when the field keeps the key.
    pub(crate) fn form_field_key(&mut self, key: FieldKey) -> bool {
        let Some(form) = &mut self.view.form else {
            return false;
        };
        let count = form.offered(&self.state).len();
        let has_folders = has_folders(&self.state);
        match key {
            FieldKey::Up | FieldKey::Down if form.writing == Some(Entry::Folder) => {
                let Some(list) = form.folders.as_mut().filter(|_| count > 0) else {
                    form.folders = has_folders.then(Folders::default);
                    return has_folders;
                };
                let rank = list.current;
                list.current = Some(if key == FieldKey::Down {
                    rank.map_or(0, |rank| (rank + 1) % count)
                } else {
                    rank.map_or(count - 1, |rank| (rank + count - 1) % count)
                });
                list.is_followed = true;
            }
            FieldKey::Up | FieldKey::Down => return false,
            FieldKey::Next => self.form_key(MenuKey::Next),
            FieldKey::Previous => self.form_key(MenuKey::Previous),
            FieldKey::Enter { .. } => {
                let chosen = form.folders.as_ref().and_then(|list| list.current);
                self.use_form(chosen.map_or(Id::SaveBookmark, Id::KnownFolder));
            }
            // The first time, only the list goes away.
            FieldKey::Escape if count > 0 => form.folders = None,
            FieldKey::Escape => self.leave_panel(),
        }
        true
    }

    /// What the user presses while the form has the keyboard, but none of its fields.
    pub(crate) fn form_key(&mut self, key: MenuKey) {
        self.view.last_gesture = self.view.now;
        let Some(form) = &mut self.view.form else {
            return;
        };
        let stops = form.stops();
        let rank = stops.iter().position(|&id| id == form.current).unwrap_or(0);
        let step = match key {
            MenuKey::Next => 1,
            MenuKey::Previous => stops.len() - 1,
            MenuKey::Enter => {
                let current = form.current;
                return self.use_form(current);
            }
            MenuKey::Close => return self.leave_panel(),
            _ => return,
        };
        let next = stops[(rank + step) % stops.len()];
        form.current = next;
        form.writing = None;
        form.folders = None;
        if let Id::Entry(entry) = next {
            self.write_entry(entry);
        }
    }

    /// What a part of the form does, with the mouse, the keyboard or a screen reader.
    pub(crate) fn use_form(&mut self, id: Id) {
        let Some(form) = &mut self.view.form else {
            return;
        };
        match id {
            Id::Entry(entry) => self.write_entry(entry),
            Id::ShowFolders => {
                let is_open = !form.offered(&self.state).is_empty();
                self.write_entry(Entry::Folder);
                if let Some(form) = self.view.form.as_mut().filter(|_| !is_open) {
                    form.folders = Some(Folders::default());
                }
            }
            Id::KnownFolder(index) => {
                let name = form
                    .offered(&self.state)
                    .get(index)
                    .map(|&name| name.into());
                if let Some(name) = name {
                    form.subject.texts[Entry::Folder as usize] = name;
                    self.write_entry(Entry::Folder);
                }
            }
            Id::RemoveBookmark => {
                let command = json!({ "cmd": "remove-bookmark", "id": form.subject.known });
                self.send(command);
                self.leave_panel();
            }
            Id::SaveBookmark => {
                let mut needed = [Entry::Title, Entry::Address].into_iter();
                match needed.find(|&entry| form.text(entry).is_empty()) {
                    Some(entry) => {
                        form.missing = Some(entry);
                        self.write_entry(entry);
                    }
                    None => {
                        let command = kept(form);
                        self.send(command);
                        self.leave_panel();
                    }
                }
            }
            Id::LeaveForm => self.leave_panel(),
            _ => {}
        }
    }
}

fn kept(form: &Form) -> Value {
    let [title, url, folder] = &form.subject.texts;
    let mut command =
        json!({ "cmd": "add-bookmark", "title": title, "url": url, "folder": folder });
    if let Some(id) = form.subject.known {
        command["cmd"] = json!("edit-bookmark");
        command["id"] = json!(id);
    }
    command
}
