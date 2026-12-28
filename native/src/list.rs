//! The list of the downloads while it is open: its keyboard, and what its buttons ask. `bars/downloads.rs` draws it.

use serde_json::json;

use crate::{
    downloads::{self, Action, failures},
    file,
    guard::Hand,
    interface::Interface,
    menu::MenuKey,
    scene::Id,
};

#[derive(Debug, Default)]
pub struct List {
    /// What Enter uses.
    pub current: Option<Id>,
    /// Its place among the others: the next one replaces it when it goes away.
    rank: usize,
    /// What is open about the files.
    pub open: file::Open,
    pub scroll: f64,
    /// The keyboard moved: its line must be in sight.
    pub is_followed: bool,
}

/// Something for the keyboard, and the file that it is about.
type Stop = (Id, Option<u32>);

impl Interface {
    /// Opens the list, or closes it.
    pub fn toggle_list(&mut self) {
        if self.view.list.is_some() {
            return self.leave_panel();
        }
        self.stop_typing();
        self.close_menu();
        self.close_panels();
        self.view.last_gesture = self.view.now;
        self.view.list = Some(List::default());
    }

    /// Opens the list for a file that waits for an answer, unless the user is busy here: the button of the downloads
    /// already says it.
    pub fn offer_list(&mut self) {
        if !self.is_busy() && !self.has_question() {
            self.toggle_list();
        }
    }

    /// The user sees the files that were lost, here or in the page of the interface.
    pub fn read_failures(&mut self) {
        self.view.known_failures = failures(&self.state.downloads).collect();
    }

    fn stops(&self) -> Vec<Stop> {
        let items = &self.state.downloads;
        let mut stops: Vec<Stop> = Vec::new();
        if downloads::can_forget_all(items) {
            stops.push((Id::ForgetDownloads, None));
        }
        for item in items {
            let row = downloads::row(item, self.texts());
            let main = row.main.map(|_| Id::Download(item.id));
            let controls = row.controls.into_iter();
            let controls = controls.map(|action| Id::UseDownload(item.id, action));
            let known = self.view.list.as_ref().map(|list| list.open);
            let known = known.filter(|&open| file::is_shown(item, open));
            let known = known.map(|open| file::sheet(item, open, &self.state, self.texts()));
            let known = known.map(|sheet| sheet.stops()).unwrap_or_default();
            let known = (known.into_iter()).map(|action| Id::UseDownload(item.id, action));
            stops.extend(
                (main.into_iter().chain(controls).chain(known)).map(|id| (id, Some(item.id))),
            );
        }
        stops
    }

    /// The files change while the list is open.
    pub(crate) fn follow_list(&mut self) {
        if self.view.list.is_none() {
            return;
        }
        self.read_failures();
        let stops = self.stops();
        if let Some(list) = &mut self.view.list
            && let Some(current) = list.current
        {
            match stops.iter().position(|&(id, _)| id == current) {
                Some(rank) => list.rank = rank,
                None => {
                    let nearest = list.rank.min(stops.len().saturating_sub(1));
                    list.current = stops.get(nearest).map(|&(id, _)| id);
                }
            }
        }
    }

    /// What the user presses while the list has the keyboard.
    pub(crate) fn list_key(&mut self, key: MenuKey) {
        self.view.last_gesture = self.view.now;
        let stops = self.stops();
        let Some(list) = &mut self.view.list else {
            return;
        };
        let count = stops.len();
        let rank = list
            .current
            .and_then(|current| stops.iter().position(|&(id, _)| id == current));
        // The first button of each file.
        let mut firsts =
            (0..count).filter(|&place| place == 0 || stops[place].1 != stops[place - 1].1);
        let next = match key {
            MenuKey::Close => return self.leave_panel(),
            MenuKey::Enter => {
                if let Some(rank) = rank {
                    self.press_list(stops[rank].0);
                }
                return;
            }
            MenuKey::Letter(_) | MenuKey::Right | MenuKey::Left => return,
            _ if count == 0 => return,
            MenuKey::First => 0,
            MenuKey::Last => count - 1,
            MenuKey::Next => rank.map_or(0, |rank| (rank + 1) % count),
            MenuKey::Previous => rank.map_or(count - 1, |rank| (rank + count - 1) % count),
            MenuKey::Down => firsts
                .find(|&place| rank.is_none_or(|rank| place > rank))
                .unwrap_or(0),
            MenuKey::Up => {
                let is_before = |&place: &usize| {
                    rank.is_none_or(|rank| place < rank && stops[place].1 != stops[rank].1)
                };
                let firsts: Vec<usize> = firsts.collect();
                let before = firsts.iter().copied().rfind(is_before);
                before.unwrap_or(firsts[firsts.len() - 1])
            }
        };
        list.current = Some(stops[next].0);
        list.rank = next;
        list.is_followed = true;
    }

    /// The same as `use_list`, for the keyboard or a screen reader.
    pub(crate) fn press_list(&mut self, id: Id) {
        if self.may_press(id, Hand::Still) {
            self.guard.used(id, self.view.now);
            self.use_list(id);
        }
    }

    /// What a button of the list does.
    pub(crate) fn use_list(&mut self, id: Id) {
        let texts = self.texts();
        let command = match id {
            Id::ForgetDownloads => Some(json!({ "cmd": "forget-downloads" })),
            Id::UseDownload(file, action) => return self.use_file(file, action),
            Id::Download(file) => {
                let mut items = self.state.downloads.iter();
                let item = items.find(|item| item.id == file);
                item.and_then(|item| downloads::row(item, texts).main)
                    .and_then(|action| action.command(file))
            }
            _ => None,
        };
        if let Some(command) = command {
            self.send(command);
        }
    }

    fn use_file(&mut self, file: u32, action: Action) {
        let texts = self.texts();
        // What it was drawn for may be over.
        let is_there = self
            .stops()
            .iter()
            .any(|&(id, _)| id == Id::UseDownload(file, action));
        let mut items = self.state.downloads.iter();
        let item = items.find(|item| item.id == file);
        let (Some(item), Some(list), true) = (item, &mut self.view.list, is_there) else {
            return;
        };
        let before = list.open;
        let command = action
            .command(file)
            .or_else(|| file::command(action, item, before, &self.state));
        let open = &mut list.open;
        let next = match action {
            Action::Details => {
                *open = file::Open {
                    details: (open.details != Some(file)).then_some(file),
                    ..file::Open::default()
                };
                None
            }
            Action::Sandbox => {
                open.sandbox = Some((file, false));
                file::sheet(item, *open, &self.state, texts).first()
            }
            Action::Network => {
                open.sandbox = open.sandbox.map(|(file, network)| (file, !network));
                Some(Action::Network)
            }
            Action::LeaveSandbox | Action::OpenSandbox => {
                open.sandbox = None;
                Some(Action::Sandbox)
            }
            Action::AskToShare => {
                open.sharing = Some(file);
                file::sheet(item, *open, &self.state, texts).first()
            }
            Action::LeaveSharing | Action::Share => {
                open.sharing = None;
                Some(Action::AskToShare)
            }
            _ => None,
        };
        if let Some(next) = next {
            list.current = Some(Id::UseDownload(file, next));
            list.is_followed = true;
        }
        // These ones show another page.
        let is_leaving =
            action == Action::Report || action == Action::Look && !self.state.analysis.is_on;
        if is_leaving {
            self.close_panels();
        }
        if let Some(command) = command {
            self.send(command);
        }
    }
}
