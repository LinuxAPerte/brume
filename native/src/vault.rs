//! The panel that fills the form of the page with a saved password: the accounts of this site, by their names. The bars
//! never receive a password. `ui/vault.js` is the same panel in the web interface. `bars/vault.rs` draws it.

use serde_json::json;

use crate::{
    guard::Hand,
    interface::Interface,
    menu::MenuKey,
    scene::Id,
    state::{Kind, Login, State},
    texts::Texts,
};

/// The panel while it is open.
#[derive(Debug, Default)]
pub struct Panel {
    /// The site that it can fill.
    origin: Option<String>,
    /// What Enter uses.
    pub current: Option<Id>,
    pub scroll: f64,
    /// The keyboard moved: its line must be in sight.
    pub is_followed: bool,
}

/// The accounts of exactly this page. Brume checks again before it writes anything.
pub fn accounts(state: &State) -> impl Iterator<Item = &Login> {
    let page = state.page.as_ref();
    let page = page.filter(|page| page.kind == Kind::Page && page.problem.is_none());
    let origin = page.and_then(|page| page.origin.as_ref());
    let logins = state.vault.logins.iter();
    logins.filter(move |login| Some(&login.origin) == origin)
}

pub fn name(login: &Login, texts: Texts) -> String {
    if login.username.is_empty() {
        texts.get("vault.no-name")
    } else {
        login.username.clone()
    }
}

impl Interface {
    /// Opens the panel, or closes it. Without an account for this page, there is none.
    pub fn toggle_accounts(&mut self) {
        if self.view.accounts.is_some() {
            return self.leave_panel();
        }
        if accounts(&self.state).next().is_none() {
            return;
        }
        let page = self.state.page.as_ref();
        let origin = page.and_then(|page| page.origin.clone());
        self.stop_typing();
        self.close_menu();
        self.close_panels();
        self.view.last_gesture = self.view.now;
        self.view.accounts = Some(Panel {
            origin,
            ..Panel::default()
        });
    }

    /// A page can go to another site by itself: the user chose an account for the one before.
    pub(crate) fn follow_accounts(&mut self) {
        let Some(panel) = &self.view.accounts else {
            return;
        };
        let page = self.state.page.as_ref();
        let is_same = page.is_some_and(|page| page.origin == panel.origin);
        let stops = self.account_stops();
        if !is_same || stops.is_empty() {
            return self.leave_panel();
        }
        if let Some(panel) = &mut self.view.accounts {
            panel.current = panel.current.filter(|current| stops.contains(current));
        }
    }

    fn account_stops(&self) -> Vec<Id> {
        accounts(&self.state)
            .map(|login| Id::Account(login.id))
            .collect()
    }

    /// What the user presses while the panel has the keyboard.
    pub(crate) fn accounts_key(&mut self, key: MenuKey) {
        self.view.last_gesture = self.view.now;
        let stops = self.account_stops();
        let count = stops.len();
        let Some(panel) = self.view.accounts.as_mut().filter(|_| count > 0) else {
            return;
        };
        let rank = panel
            .current
            .and_then(|current| stops.iter().position(|&id| id == current));
        let next = match key {
            MenuKey::Close => return self.leave_panel(),
            MenuKey::Enter => {
                if let Some(current) = panel.current {
                    self.press_account(current);
                }
                return;
            }
            MenuKey::Letter(_) | MenuKey::Right | MenuKey::Left => return,
            MenuKey::First => 0,
            MenuKey::Last => count - 1,
            MenuKey::Down | MenuKey::Next => rank.map_or(0, |rank| (rank + 1) % count),
            MenuKey::Up | MenuKey::Previous => {
                rank.map_or(count - 1, |rank| (rank + count - 1) % count)
            }
        };
        panel.current = Some(stops[next]);
        panel.is_followed = true;
    }

    /// The keyboard or a screen reader, which can use a line that is out of sight. It waits like the mouse.
    pub(crate) fn press_account(&mut self, id: Id) {
        if self.may_press(id, Hand::Still) {
            self.guard.used(id, self.view.now);
            self.fill(id);
        }
    }

    /// The page receives this account, and the keyboard.
    pub(crate) fn fill(&mut self, id: Id) {
        if let Id::Account(id) = id
            && accounts(&self.state).any(|login| login.id == id)
        {
            self.close_panels();
            self.send(json!({ "cmd": "vault", "action": "fill", "id": id }));
        }
    }
}
