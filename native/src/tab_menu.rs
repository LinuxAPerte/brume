//! The menu of a tab or of a pinned site, with the groups where the tab can go. The same as `ui/tab-menu.js`.

use serde_json::{Value, json};

use crate::{
    art::{Icon, icons},
    menu::{Item, Line, Mark, Menu},
    state::{Kind, State, Tab},
    texts::Texts,
};

/// `pin` is the bookmark of a pinned site, whose tab can be closed. Nothing when both are gone.
pub fn lines(
    state: &State,
    menu: &Menu,
    (tab, pin): (Option<u32>, Option<u32>),
    texts: Texts,
) -> Vec<Line> {
    let tab = state.tabs.list.iter().find(|one| Some(one.id) == tab);
    if tab.is_none() && pin.is_none() {
        return Vec::new();
    }
    let item = |label: &str, icon: &'static Icon, command: Value| {
        Item::new(texts.get(label), Mark::Icon(icon), command)
    };
    let group = |action: &str, id: u32| json!({ "cmd": "group", "action": action, "id": id });
    let mut lines = Vec::new();
    let page = tab.filter(|tab| tab.kind == Kind::Page);
    if let Some(pin) = pin {
        lines.push(item("pin.remove", &icons::PIN, group("unpin", pin)));
    } else if let Some(tab) = page.filter(|tab| !tab.veiled) {
        let command = json!({ "cmd": "group", "action": "pin", "tab": tab.id });
        lines.push(item("pin.add", &icons::PIN, command));
    }
    if let (Some(tab), None) = (tab, pin) {
        lines.push(Item {
            inside: places(state, menu, tab, texts),
            ..item("group.move", &icons::GROUP, Value::Null)
        });
    }
    let mut parts = vec![lines];
    if let Some(tab) = page {
        let id = tab.id;
        let copies = json!({ "cmd": "duplicate-tab", "id": id });
        parts[0].push(item("tab.duplicate-short", &icons::COPY, copies));
        if !tab.veiled {
            let command = json!({ "cmd": "copy-address", "id": id });
            parts[0].push(item("tab.copy-address", &icons::LINK, command));
        }
        let (label, icon) = if tab.muted {
            ("tab.unmute", &icons::SPEAKER_HIGH)
        } else {
            ("tab.mute", &icons::SPEAKER_SLASH)
        };
        let sleep = json!({ "cmd": "group", "action": "sleep", "tab": id });
        let mute = json!({ "cmd": "mute-tab", "id": id, "muted": !tab.muted });
        parts.push(vec![
            Item {
                is_disabled: tab.sleep == "closed",
                ..item("tab.sleep", &icons::MOON, sleep)
            },
            item(label, icon, mute),
        ]);
    }
    let mut last = Vec::new();
    if let Some(tab) = tab {
        let id = tab.id;
        last.push(Item {
            keys: "Ctrl W".to_owned(),
            ..item(
                "tab.close-short",
                &icons::X,
                json!({ "cmd": "close-tab", "id": id }),
            )
        });
        let (label, command, count) = if let Some(group) = tab.group {
            let command = json!({ "cmd": "group", "action": "close", "id": group, "except": id });
            let siblings = state.tabs.list.iter().filter(|one| one.group == tab.group);
            ("group.close-others", command, siblings.count())
        } else {
            let command = json!({ "cmd": "close-other-tabs", "id": id });
            ("tab.close-others-short", command, state.tabs.list.len())
        };
        last.push(Item {
            is_disabled: count < 2,
            ..item(label, &icons::CLOSE_OTHERS, command)
        });
    }
    last.push(Item {
        keys: format!("Ctrl {} T", texts.get("key.shift")),
        is_disabled: !state.tabs.can_reopen,
        ..item(
            "tab.reopen-short",
            &icons::ARROW_COUNTER_CLOCKWISE,
            json!({ "cmd": "run", "action": "reopen-tab" }),
        )
    });
    parts.push(last);
    ruled(parts)
}

/// Where the tab can go.
fn places(state: &State, menu: &Menu, tab: &Tab, texts: Texts) -> Vec<Line> {
    let go = |group: Option<u32>| json!({ "cmd": "group", "action": "move", "tab": tab.id, "group": group });
    let others = state.tabs.groups.iter();
    let others = others
        .filter(|known| Some(known.id) != tab.group)
        .map(|known| {
            let name = texts.group(&known.name);
            Item::new(name, Mark::Colour(known.colour), go(Some(known.id)))
        });
    let mut own = Vec::new();
    let mut keys = String::new();
    if tab.group.is_some() {
        own.push(Item::new(
            texts.get("group.leave"),
            Mark::Icon(&icons::X),
            go(None),
        ));
    } else {
        keys = format!("Alt {} G", texts.get("key.shift"));
    }
    let make = json!({
        "cmd": "open", "panel": "group-edit", "data": { "tab": tab.id, "x": menu.x, "y": menu.y },
    });
    own.push(Item {
        keys,
        ..Item::new(texts.get("group.new"), Mark::Icon(&icons::PLUS), make)
    });
    ruled(vec![others.collect(), own])
}

/// A rule between the parts that have something.
fn ruled(parts: Vec<Vec<Item>>) -> Vec<Line> {
    let mut lines = Vec::new();
    for part in parts.into_iter().filter(|part| !part.is_empty()) {
        if !lines.is_empty() {
            lines.push(Line::Rule);
        }
        lines.extend(part.into_iter().map(Line::Item));
    }
    lines
}
