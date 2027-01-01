//! What the interface knows of the tabs, of their groups and of the pinned sites.

use std::collections::HashMap;

use serde_json::{Value, json};

use super::{
    super::{App, sleep::Step, tabs::Group},
    cut, without_credentials,
};

fn list_of(state: &Value) -> impl Iterator<Item = &Value> {
    state["list"].as_array().into_iter().flatten()
}

/// The fields that are not as in `former`. In the list, a tab that did not change is only named: with many of them, one
/// new title would send them all again. `ui/bridge.js` puts them back.
pub(super) fn news(tabs: &Value, former: &Value) -> Value {
    let known: HashMap<_, _> = list_of(former)
        .map(|tab| (tab["id"].as_u64(), tab))
        .collect();
    let shorten = |tab: &Value| match known.get(&tab["id"].as_u64()) {
        Some(&same) if same == tab => tab["id"].clone(),
        _ => tab.clone(),
    };
    let fields = tabs.as_object().into_iter().flatten();
    fields
        .filter(|(field, value)| former[field.as_str()] != **value)
        .map(|(field, value)| {
            let value = if field == "list" {
                list_of(tabs).map(shorten).collect()
            } else {
                value.clone()
            };
            (field.clone(), value)
        })
        .collect()
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_that_did_not_change_is_only_named() {
        let tab = |id: u32, title: &str| json!({ "id": id, "title": title });
        let former =
            json!({ "list": [tab(1, "a"), tab(2, "b"), tab(3, "c")], "active": 1, "pins": [] });
        let now =
            json!({ "list": [tab(3, "c"), tab(2, "new"), tab(4, "d")], "active": 4, "pins": [] });
        assert_eq!(
            news(&now, &former),
            json!({ "list": [3, tab(2, "new"), tab(4, "d")], "active": 4 })
        );
        let other = json!({ "list": former["list"], "active": 2, "pins": [] });
        assert_eq!(news(&other, &former), json!({ "active": 2 }));
        assert_eq!(news(&former, &former), json!({}));
    }
}
