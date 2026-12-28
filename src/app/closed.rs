//! The tabs closed since Brume started: what is shown of them, and how they come back. They are only in memory.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use url::Url;

use super::{
    App,
    state::{cut, without_credentials},
    tab::{Kind, TabId},
    tabs::{ClosedTab, Tabs},
    veil::is_in,
};
use crate::{clock, platform::clock::on_the_wall, ui::Icons};

const DAY: i64 = 86_400;

/// The last one first. Those of the sites that the user hides are never shown, even when nobody shares the screen.
fn shown<'a>(tabs: &'a Tabs, hidden: &'a BTreeSet<String>) -> impl Iterator<Item = &'a ClosedTab> {
    tabs.closed()
        .filter(|closed| hidden.is_empty() || !is_in(&closed.url, hidden))
}

/// Seconds since 1970 on the clock of the user, from the milliseconds of a script.
fn local(milliseconds: u64) -> i64 {
    on_the_wall((milliseconds / 1000) as i64)
}

fn state(tabs: &Tabs, hidden: &BTreeSet<String>, icons: &Icons) -> Value {
    let list = shown(tabs, hidden).map(|closed| {
        json!({
            "id": closed.id,
            "title": cut(&closed.title),
            "url": cut(&without_credentials(&closed.url)),
            "icon": icons.closed_name(closed.id, &closed.url),
            "closed": closed.time,
        })
    });
    list.collect()
}

/// For the bars that Brume draws: they do not know the clock of the user.
pub(super) fn add_clock(closed: &mut Value) {
    let today = local(clock::milliseconds()).div_euclid(DAY);
    for closed in closed.as_array_mut().into_iter().flatten() {
        let time = local(closed["closed"].as_u64().unwrap_or_default());
        closed["localTime"] = time.into();
        closed["isToday"] = (time.div_euclid(DAY) == today).into();
    }
}

impl App {
    pub(super) fn closed_state(&self) -> Value {
        state(&self.tabs, &self.settings.veiled_sites, &self.icons)
    }

    /// Only keeps the icons of the open tabs, and of the closed ones that are shown.
    pub(super) fn forget_closed_icons(&self) {
        let closed = shown(&self.tabs, &self.settings.veiled_sites);
        let closed: Vec<_> = closed
            .filter(|closed| closed.has_icon)
            .map(|closed| closed.id)
            .collect();
        self.icons
            .retain(|tab| self.tabs.get(tab).is_some() || closed.contains(&tab));
    }

    /// Opens again the last one, even if its site is hidden.
    pub(super) fn reopen_tab(&mut self) {
        if let Some(closed) = self.tabs.take_closed() {
            self.reopen(&closed);
        }
    }

    pub(super) fn reopen_closed(&mut self, id: TabId) {
        if let Some(closed) = self.tabs.take_closed_tab(id) {
            self.reopen(&closed);
        }
    }

    fn reopen(&mut self, closed: &ClosedTab) {
        self.forget_closed_icons();
        let Ok(url) = Url::parse(&closed.url) else {
            return;
        };
        let id = self.tabs.add(Kind::Page, Some(closed.index)).id;
        // Its place can be in the middle of a group now.
        self.tabs.arrange();
        self.open(id, &url);
        self.select_tab(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{grouping::GroupCommand, tab::Tab};

    /// Closes a new tab that was changed so, and returns its number.
    fn close(tabs: &mut Tabs, change: impl FnOnce(&mut Tab)) -> TabId {
        let tab = tabs.add(Kind::Page, None);
        change(tab);
        let id = tab.id;
        tabs.close(id);
        id
    }

    #[test]
    fn the_interface_can_ask_for_one_of_them() {
        let command = serde_json::from_value(json!({ "action": "reopen", "id": 7 }));
        assert!(matches!(command, Ok(GroupCommand::Reopen { id: 7 })));
    }

    #[test]
    fn the_interface_knows_what_was_closed_but_not_on_the_hidden_sites() {
        let mut tabs = Tabs::default();
        let first = close(&mut tabs, |tab| {
            tab.url = "https://ada:secret@example.com/1".into();
            tab.title = " One ".into();
        });
        close(&mut tabs, |tab| tab.url = "https://www.example.org/".into());
        let last = close(&mut tabs, |tab| {
            tab.url = "https://example.com/2".into();
        });
        let folder = std::env::temp_dir().join("brume-no-icons");
        let icons = Icons::new(folder);
        icons.set(first, vec![1]);
        let hidden = BTreeSet::from(["example.org".to_owned()]);
        let mut found = state(&tabs, &hidden, &icons);
        for closed in found.as_array_mut().unwrap() {
            let time = closed["closed"].take().as_u64().unwrap();
            assert!(crate::clock::milliseconds().abs_diff(time) < 60_000);
        }
        let expected = json!([
            { "id": last, "title": "", "url": "https://example.com/2", "icon": null, "closed": null },
            {
                "id": first,
                "title": "One",
                "url": "https://example.com/1",
                "icon": format!("closed{first}"),
                "closed": null,
            },
        ]);
        assert_eq!(found, expected);
        assert_eq!(
            state(&tabs, &BTreeSet::new(), &icons)
                .as_array()
                .unwrap()
                .len(),
            3
        );
    }
}
