//! Adding an extension: its link, the file of its store, the question, then the folder that the engine loads. Nothing is
//! written before the user said yes.

use std::{fs, io, path::Path, thread};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use url::Url;

use super::{App, list::shown};
use crate::{
    app::tab::Tab,
    extensions::{
        adapt, links,
        package::{self, Package},
        rights::{self, Details},
    },
    storage::settings::Extension,
};

pub enum Adding {
    /// The number of the request to the store.
    Fetching(u32),
    /// Its file is being checked, or written once the user said yes.
    Working(Work),
    Asking(Box<Asked>),
    Refused(Value),
}

pub struct Asked {
    package: Package,
    details: Details,
    /// It takes the place of an older version.
    is_update: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Work {
    Check(u32),
    Install(String),
}

impl Adding {
    pub fn state(&self) -> Value {
        match self {
            Self::Fetching(_) | Self::Working(Work::Check(_)) => json!({ "step": "fetching" }),
            Self::Working(Work::Install(_)) => json!({ "step": "installing" }),
            Self::Asking(asked) => {
                let mut state = shown(asked.package.id(), &asked.details);
                state["step"] = "asking".into();
                state["isUpdate"] = asked.is_update.into();
                state
            }
            Self::Refused(why) => json!({ "step": "refused", "why": why }),
        }
    }
}

pub fn refusal(code: &str) -> Value {
    json!({ "code": code })
}

/// What a sentence needs to say why: the name of the reason, then what it is about.
fn reason(refusal: impl serde::Serialize) -> Value {
    match json!(refusal) {
        Value::Object(only) => {
            let named = only.into_iter().next();
            named.map_or(
                Value::Null,
                |(code, about)| json!({ "code": code, "about": about }),
            )
        }
        code => json!({ "code": code }),
    }
}

/// Opens a file, reads what it asks for, and prepares it for Brume.
pub fn check(
    open: impl FnOnce() -> Result<Package, package::Refusal>,
    language: &str,
) -> Result<(Package, Details), Value> {
    let mut package = open().map_err(reason)?;
    let details = rights::read(&package, language).map_err(reason)?;
    // Only the engine of Windows needs it changed.
    if cfg!(windows) {
        adapt::adapt(&mut package).map_err(reason)?;
    }
    Ok((package, details))
}

/// `folder` has the versions of one extension.
pub fn write(folder: &Path, package: &Package, details: &Details) -> io::Result<()> {
    let place = folder.join(&details.version);
    // What was left when it was removed, or when Brume was stopped in the middle.
    if place.exists() {
        fs::remove_dir_all(&place)?;
    }
    fs::create_dir_all(folder)?;
    package.write(&place)?;
    let card = serde_json::to_vec(details)?;
    fs::write(super::card(folder, &details.version), card)
}

impl App {
    /// The page of an extension that Brume can add.
    pub(in crate::app) fn offers_extension(&self, tab: &Tab) -> bool {
        let link = links::offered(&tab.url).filter(|_| tab.shows_page());
        link.is_some_and(|link| self.extension(link.id()).is_none())
    }

    /// The user typed or pasted this address. The page of the store opens too, behind the question.
    pub(in crate::app) fn offer_extension(&mut self, address: &Url) {
        let link = links::offered(address.as_str());
        if link.is_some_and(|link| self.extension(link.id()).is_none()) {
            self.add(|app| app.add_extension(address.as_str()));
        }
    }

    /// Opens the card, unless it is there.
    pub(super) fn add(&mut self, find: impl FnOnce(&mut Self)) {
        let is_shown = self.extensions.adding.is_some();
        find(self);
        if !is_shown && self.extensions.adding.is_some() {
            self.open_panel("add-extension");
        }
    }

    /// `text` is a link, or something else that the user took for one.
    pub(super) fn add_extension(&mut self, text: &str) {
        let Some(link) = links::offered(text) else {
            return self.refuse_extension(refusal("link"));
        };
        if self.extension(link.id()).is_some() {
            return self.toast("extension-known");
        }
        if let Some(search) = link.elsewhere() {
            return self.refuse_extension(json!({ "code": "firefox", "search": search }));
        }
        self.fetch_extension(link);
    }

    /// A file that the user dropped on the page of the extensions, in base64.
    pub(super) fn add_extension_file(&mut self, file: &str) {
        match STANDARD.decode(file) {
            Ok(file) => self.check_extension(move || package::from_file(file)),
            Err(_) => self.refuse_extension(refusal("damaged")),
        }
    }

    pub(super) fn refuse_extension(&mut self, why: Value) {
        self.extensions.adding = Some(Adding::Refused(why));
    }

    pub(super) fn check_extension(
        &mut self,
        open: impl FnOnce() -> Result<Package, package::Refusal> + Send + 'static,
    ) {
        let work = Work::Check(self.extensions.next_request());
        self.extensions.adding = Some(Adding::Working(work.clone()));
        let language = self.extension_language();
        let remote = self.queue.remote();
        thread::spawn(move || {
            let checked = check(open, language);
            remote.run(move |app| {
                // The user can close the card meanwhile.
                if app.extensions.does(&work) {
                    app.ask_about_extension(checked);
                }
            });
        });
    }

    fn ask_about_extension(&mut self, checked: Result<(Package, Details), Value>) {
        let (package, details) = match checked {
            Ok(checked) => checked,
            Err(why) => return self.refuse_extension(why),
        };
        let id = package.id();
        let is_update = self.updates(id, &details);
        if !is_update && self.extension(id).is_some() {
            self.extensions.adding = None;
            return self.toast("extension-known");
        }
        self.keep_extension_icon(id, &details);
        self.extensions.adding = Some(Adding::Asking(Box::new(Asked {
            package,
            details,
            is_update,
        })));
    }

    /// The user said yes. Only the interface can say it.
    pub(super) fn accept_extension(&mut self) {
        let is_asking = |it: &mut Adding| matches!(it, Adding::Asking(_));
        let Some(Adding::Asking(asked)) = self.extensions.adding.take_if(is_asking) else {
            return;
        };
        let Asked {
            package,
            details,
            is_update,
        } = *asked;
        let id = package.id().to_owned();
        self.extensions.adding = Some(Adding::Working(Work::Install(id.clone())));
        let folder = self.paths.extensions.join(&id);
        let remote = self.queue.remote();
        thread::spawn(move || {
            let written = write(&folder, &package, &details);
            remote.run(move |app| match written {
                Err(_) => app.refuse_extension(refusal("storage")),
                Ok(()) if is_update => {
                    app.extensions.adding = None;
                    app.keep_update(&id, details.version, false);
                    app.toast("extension-updated");
                }
                Ok(()) => app.keep_extension(id, details),
            });
        });
    }

    fn keep_extension(&mut self, id: String, details: Details) {
        self.settings.extensions.push(Extension {
            id: id.clone(),
            version: details.version.clone(),
            is_on: true,
            is_pinned: false,
            waiting: None,
            former: None,
        });
        self.save_settings();
        self.learn_extension(id, details);
        self.load_extensions();
    }

    pub(super) fn forget_adding(&mut self) {
        // What is being written goes to its end.
        let may_stop = |it: &mut Adding| !matches!(it, Adding::Working(Work::Install(_)));
        self.extensions.adding.take_if(may_stop);
    }
}
