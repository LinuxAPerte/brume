//! The extensions of the user, as the interface shows them, and what the user can do with each.

use std::{collections::HashMap, fs, path::Path};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use url::Url;

use super::App;
use crate::{extensions::rights::Details, storage::settings::Extension};

/// What the interface knows of an extension. It asks for its icon by the name given here.
pub fn shown(id: &str, details: &Details) -> Value {
    let mut state = json!(details);
    let icon = details
        .icon
        .as_ref()
        .map(|_| icon_name(id, &details.version));
    state["icon"] = json!(icon);
    state["id"] = json!(id);
    state
}

fn icon_name(id: &str, version: &str) -> String {
    format!("{id}/{version}")
}

/// What was read in each extension when it was added.
#[derive(Default)]
pub struct Known {
    details: HashMap<String, Details>,
    /// Goes up when the interface has something else to draw.
    pub revision: u64,
}

impl Known {
    fn learn(&mut self, id: String, details: Details) {
        self.details.insert(id, details);
        self.revision += 1;
    }

    pub fn details(&self, id: &str) -> Option<&Details> {
        self.details.get(id)
    }

    fn page(&self, id: &str, choose: impl Fn(&Details) -> Option<&String>) -> Option<String> {
        let path = choose(self.details.get(id)?)?;
        Some(format!("chrome-extension://{id}/{path}"))
    }

    pub fn popup(&self, id: &str) -> Option<String> {
        self.page(id, |details| details.popup.as_ref())
    }
}

impl App {
    pub(in crate::app) fn extension(&self, id: &str) -> Option<&Extension> {
        self.settings.extensions.iter().find(|one| one.id == id)
    }

    /// Without its card, an extension only shows its identifier, and can still be removed.
    pub(in crate::app) fn learn_extensions(&mut self) {
        self.sweep_extensions();
        for one in self.settings.extensions.clone() {
            self.learn_version(&one.id, &one.version);
        }
    }

    /// The engine can open again after an update was written.
    pub(super) fn learn_version(&mut self, id: &str, version: &str) {
        let known = self.extensions.known.details(id);
        if known.is_some_and(|details| details.version == version) {
            return;
        }
        let read = fs::read(super::card(&self.paths.extensions.join(id), version)).ok();
        if let Some(details) = read.and_then(|text| serde_json::from_slice(&text).ok()) {
            self.learn_extension(id.to_owned(), details);
        }
    }

    pub(super) fn learn_extension(&mut self, id: String, details: Details) {
        self.keep_extension_icon(&id, &details);
        self.extensions.known.learn(id, details);
    }

    pub(super) fn keep_extension_icon(&self, id: &str, details: &Details) {
        let icon = details
            .icon
            .as_ref()
            .and_then(|icon| STANDARD.decode(icon).ok());
        if let Some(icon) = icon {
            self.icons
                .keep_extension(icon_name(id, &details.version), icon);
        }
    }

    pub(in crate::app) fn extensions_state(&self) -> Value {
        let known = &self.extensions.known;
        let line = |one: &Extension| {
            let mut state = match known.details(&one.id) {
                Some(details) => shown(&one.id, details),
                None => json!({ "id": one.id, "name": one.id, "version": one.version }),
            };
            state["waiting"] = json!(one.waiting);
            state["isOn"] = json!(one.is_on);
            state["isPinned"] = json!(one.is_pinned);
            state["isSilent"] = json!(self.extensions.silent.get(&one.id) == Some(&true));
            state["isBroken"] = json!(self.extensions.answers.get(&one.id) == Some(&false));
            state
        };
        self.settings.extensions.iter().map(line).collect()
    }

    pub(super) fn change_extension(&mut self, id: &str, change: impl FnOnce(&mut Extension)) {
        let mut chosen = self.settings.extensions.iter_mut();
        if let Some(one) = chosen.find(|one| one.id == id) {
            change(one);
            self.extensions.known.revision += 1;
            self.save_settings();
        }
    }

    pub(in crate::app) fn turn_extension(&mut self, id: &str, is_on: bool) {
        self.extensions.silent.remove(id);
        self.change_extension(id, |one| one.is_on = is_on);
        if self.extensions.answers.get(id) == Some(&true) {
            if let Some(view) = self.any_page() {
                view.turn_extension(id, is_on);
            }
        } else if is_on {
            // It was off when Brume started, or did not start.
            self.extensions.answers.remove(id);
            self.load_extensions();
        }
    }

    pub(in crate::app) fn pin_extension(&mut self, id: &str, is_pinned: bool) {
        self.change_extension(id, |one| one.is_pinned = is_pinned);
    }

    /// Its settings leave with what the sites wrote, when Brume closes.
    pub(in crate::app) fn remove_extension(&mut self, id: &str) {
        if self.extension(id).is_none() {
            return;
        }
        if let Some(view) = self.any_page() {
            view.remove_extension(id);
        }
        self.settings.extensions.retain(|one| one.id != id);
        self.save_settings();
        self.extensions.answers.remove(id);
        self.extensions.known.details.remove(id);
        self.extensions.known.revision += 1;
        // The engine may still read it: `sweep_extensions` ends this at the next start.
        let _ = fs::remove_dir_all(self.paths.extensions.join(id));
    }

    pub(in crate::app) fn open_extension_options(&mut self, id: &str) {
        let page = self
            .extensions
            .known
            .page(id, |details| details.options.as_ref());
        if let Some(page) = page.and_then(|page| Url::parse(&page).ok()) {
            self.go(&page, true, false);
        }
    }

    /// The extensions and the versions that are no longer in the settings.
    fn sweep_extensions(&self) {
        let entries = |folder: &Path| fs::read_dir(folder).into_iter().flatten().flatten();
        for folder in entries(&self.paths.extensions) {
            let name = folder.file_name();
            let Some(one) = name.to_str().and_then(|id| self.extension(id)) else {
                let _ = fs::remove_dir_all(folder.path());
                continue;
            };
            let kept = [one.version.clone(), format!("{}.json", one.version)];
            for entry in entries(&folder.path()) {
                if !kept.iter().any(|name| entry.file_name() == name.as_str()) {
                    let path = entry.path();
                    let _ = fs::remove_dir_all(&path).or_else(|_| fs::remove_file(&path));
                }
            }
        }
    }
}
