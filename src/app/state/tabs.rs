//! What the interface knows of the tabs, of their groups and of the pinned sites.

use serde_json::{Value, json};

use super::{
    super::{App, sleep::Step, tabs::Group},
    cut, without_credentials,
};

impl App {
    pub(super) fn tabs_state(&self) -> Value {
        let list: Vec<_> = self
            .tabs
            .iter()
            .map(|tab| {
                // Behind another page, its name would be seen in a shared screen.
                let is_hidden = self.veils(tab) && self.tabs.active_id() != Some(tab.id);
                let shown = |text: &str| {
                    let text = if is_hidden { "" } else { text };
                    cut(text).into_owned()
                };
                json!({
                    "id": tab.id,
                    "kind": tab.kind,
                    "opened": tab.opened,
                    "group": tab.group,
                    "pin": tab.pin,
                    "picture": tab.look(),
                    "news": tab.has_news,
                    "veiled": is_hidden,
                    "title": shown(tab.shown_title()),
                    "url": shown(&without_credentials(tab.shown_url())),
                    "icon": tab.icon.filter(|_| !is_hidden),
                    "loading": tab.loading,
                    "playing": tab.playing,
                    "muted": tab.muted,
                    "sleep": tab.sleep.step,
                    "gaveMemory": tab.sleep.step == Step::Closed && tab.sleep.gave_memory,
                    "waiting": tab.is_waiting(),
                    "problem": tab.problem.is_some(),
                    "bubble": tab.bubble.is_some(),
                    "asking": tab.dialog.is_some()
                        || tab.outside.is_some()
                        || self.questions.sign_ins.is_asking(tab.id)
                        || self.questions.for_tab(tab.id).is_some(),
                })
            })
            .collect();
        json!({
            "list": list,
            "active": self.tabs.active_id(),
            "groups": self.groups_state(),
            "pins": self.pins_state(),
            "kept": self.kept_groups_state(),
            "possible": self.possible_groups_state(),
            "canReopen": self.tabs.has_closed(),
            "closedToday": self.closed_state(),
        })
    }

    pub(super) fn pins_state(&self) -> Value {
        let pins = self.bookmarks.pinned().map(|pin| {
            let is_hidden = self.hides_name_of(&pin.url);
            json!({
                "id": pin.id,
                "title": if is_hidden { "" } else { &pin.title },
                "icon": self.icons.kept_name(&pin.url).filter(|_| !is_hidden),
                "veiled": is_hidden,
            })
        });
        pins.collect()
    }

    fn groups_state(&self) -> Vec<Group> {
        let shown = |group: &Group| Group {
            name: self.name_to_show(&group.name).to_owned(),
            ..group.clone()
        };
        self.tabs.groups().iter().map(shown).collect()
    }
}
