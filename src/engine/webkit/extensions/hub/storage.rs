//! What an extension stores: a file of its own, that Brume writes at each change.

use std::{fs, mem};

use serde_json::{Map, Value, json};

use super::Hub;

impl Hub {
    /// Whether the area `session` is for this kind of script.
    pub(super) fn hears_session(&self, is_own: bool) -> bool {
        is_own || self.is_session_shared.get()
    }

    /// Answers `chrome.storage`, and tells every script of the extension what changed.
    pub(super) fn store(&self, said: &Value) -> Value {
        let name = said["area"].as_str().unwrap_or_default();
        let given = &said["given"];
        let mut areas = self.areas.borrow_mut();
        let area = areas.entry(name).or_insert_with(|| json!({}));
        let Some(area) = area.as_object_mut() else {
            return Value::Null;
        };
        let named = || {
            given
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
        };
        let mut changes = Map::new();
        match said["action"].as_str() {
            Some("get") if given.is_null() => return area.clone().into(),
            Some("get") => {
                let found =
                    named().filter_map(|key| Some((key.to_owned(), area.get(key)?.clone())));
                return found.collect::<Map<_, _>>().into();
            }
            Some("set") => {
                for (key, value) in given.as_object().into_iter().flatten() {
                    let former = area.insert(key.clone(), value.clone());
                    if former.as_ref() != Some(value) {
                        let mut change = json!({ "newValue": value });
                        if let Some(former) = former {
                            change["oldValue"] = former;
                        }
                        changes.insert(key.clone(), change);
                    }
                }
            }
            Some("remove") => {
                for key in named() {
                    if let Some(former) = area.remove(key) {
                        changes.insert(key.to_owned(), json!({ "oldValue": former }));
                    }
                }
            }
            Some("clear") => {
                let former = mem::take(area).into_iter();
                changes.extend(former.map(|(key, value)| (key, json!({ "oldValue": value }))));
            }
            _ => {}
        }
        if name != "session" {
            let mut kept = areas.clone();
            kept.remove("session");
            if let Err(error) = fs::write(&self.storage, Value::from(kept).to_string()) {
                eprintln!("extension: {error}");
            }
        }
        drop(areas);
        if !changes.is_empty() {
            let frames = self.frames.borrow();
            let heard = frames
                .iter()
                .filter(|(_, frame)| name != "session" || self.hears_session(frame.is_own));
            let keys: Vec<_> = heard.map(|(key, _)| key.clone()).collect();
            drop(frames);
            for key in keys {
                self.tell(
                    &key,
                    json!({ "kind": "changed", "area": name, "changes": changes }),
                );
            }
        }
        Value::Null
    }
}
