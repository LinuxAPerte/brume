//! The extensions that the user added, on Linux. Brume runs them itself there (see `engine::extensions`): what is asked of the
//! user, the list, the button and the small window are those of Windows, in the folder `extensions`.

#[allow(dead_code, reason = "no store is asked on Linux")]
#[path = "extensions/adding.rs"]
mod adding;
#[path = "extensions/commands.rs"]
mod commands;
#[path = "extensions/list.rs"]
mod list;
#[allow(dead_code, reason = "a part of it waits for the engine of Windows")]
#[path = "extensions/window.rs"]
mod window;

use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
    time::Instant,
};

use serde_json::{Value, json};

pub use self::commands::ExtensionCommand;
use self::{
    adding::{Adding, Work, refusal},
    window::ExtensionWindow,
};
use super::App;
use crate::{
    engine::{environment::Environment, extensions, view::View},
    extensions::{links::Link, package, rights::Details},
    storage::settings::{Extension, Language},
};

const READING_TIMER: usize = 22;
/// The files of this folder are added without a question. Only a debug build looks at it, for the tests.
const TRIAL: &str = "BRUME_TRY_EXTENSIONS";

#[derive(Default)]
pub struct Extensions {
    known: list::Known,
    adding: Option<Adding>,
    window: Option<ExtensionWindow>,
    wanted: Option<String>,
    last_request: u32,
    /// When the last small window was closed.
    pressed: Option<Instant>,
    loaded: Option<Instant>,
    added: Option<Instant>,
    /// Whether each of them started.
    answers: HashMap<String, bool>,
    /// Always empty: see `ask_extensions`.
    silent: HashMap<String, bool>,
}

/// What was read in an extension when it was added, beside its folder.
fn card(folder: &Path, version: &str) -> PathBuf {
    folder.join(format!("{version}.json"))
}

impl Extensions {
    fn next_request(&mut self) -> u32 {
        self.last_request += 1;
        self.last_request
    }

    fn does(&self, work: &Work) -> bool {
        matches!(&self.adding, Some(Adding::Working(now)) if now == work)
    }

    pub fn window_view(&self) -> Option<&View> {
        self.window.as_ref()?.view()
    }

    pub fn revision(&self) -> u64 {
        self.known.revision
    }

    /// What the interface shows for a moment: the card that adds one, and the small window.
    pub fn state(&self) -> Value {
        json!({
            "adding": self.adding.as_ref().map(Adding::state),
            "window": self.window.as_ref().map(ExtensionWindow::state),
        })
    }

    /// The engine leaves: they start again with the next one.
    pub fn forget(&mut self) {
        self.window = None;
        self.answers.clear();
        extensions::unload_all();
    }
}

/// Stands for the view that Windows asks about the extensions.
struct Runner<'a> {
    app: &'a App,
    environment: &'a Environment,
}

impl Runner<'_> {
    fn turn_extension(&self, id: &str, is_on: bool) -> bool {
        let version = self.app.extension(id).map(|one| &one.version);
        match version.filter(|_| is_on) {
            Some(version) => extensions::load(
                self.environment,
                id,
                &self.app.paths.extensions.join(id).join(version),
                self.app.kept_by_extension(id),
                self.app.extension_language(),
            ),
            None => {
                extensions::unload(id);
                false
            }
        }
    }

    fn remove_extension(&self, id: &str) {
        extensions::unload(id);
        let _ = fs::remove_file(self.app.kept_by_extension(id));
    }
}

impl App {
    /// They are ready before the first page.
    pub(super) fn load_extensions(&mut self) {
        self.add_trials();
        let chosen = self.settings.extensions.iter().filter(|one| one.is_on);
        let chosen: Vec<_> = chosen.map(|one| one.id.clone()).collect();
        for id in chosen {
            if self.extensions.answers.contains_key(&id) {
                continue;
            }
            let Some(runner) = self.any_page() else {
                return;
            };
            let is_loaded = runner.turn_extension(&id, true);
            self.extensions.known.revision += 1;
            if self.extensions.does(&Work::Install(id.clone())) {
                self.extensions.adding = None;
                if is_loaded {
                    self.open_panel("extensions");
                } else {
                    self.remove_extension(&id);
                    self.refuse_extension(refusal("engine"));
                    continue;
                }
            }
            self.extensions.answers.insert(id, is_loaded);
        }
    }

    fn any_page(&self) -> Option<Runner<'_>> {
        let environment = self.engine.environment()?;
        Some(Runner {
            app: self,
            environment,
        })
    }

    fn kept_by_extension(&self, id: &str) -> PathBuf {
        let folder = self.paths.extensions.with_file_name("extensions-kept");
        folder.join(format!("{id}.json"))
    }

    fn extension_language(&self) -> &'static str {
        match self.settings.language {
            Language::French => "fr",
            Language::English => "en",
            Language::System if crate::platform::shell::speaks_french() => "fr",
            Language::System => "en",
        }
    }

    /// Those of the folder that a test gives.
    fn add_trials(&mut self) {
        let folder = env::var_os(TRIAL).filter(|_| cfg!(debug_assertions));
        let files = folder.and_then(|folder| fs::read_dir(folder).ok());
        for file in files.into_iter().flatten().flatten() {
            let Ok(content) = fs::read(file.path()) else {
                continue;
            };
            let checked = adding::check(|| package::from_file(content), "en");
            let (package, details) = match checked {
                Ok(checked) => checked,
                Err(why) => {
                    eprintln!("{} is refused: {why}", file.path().display());
                    continue;
                }
            };
            let id = package.id().to_owned();
            if self.extension(&id).is_some() {
                continue;
            }
            if adding::write(&self.paths.extensions.join(&id), &package, &details).is_ok() {
                self.settings.extensions.push(Extension {
                    id: id.clone(),
                    version: details.version.clone(),
                    is_on: true,
                    is_pinned: true,
                    waiting: None,
                    former: None,
                });
                self.save_settings();
                self.learn_extension(id, details);
            }
        }
    }

    /// The stores are not asked for anything: an extension comes from a file.
    fn fetch_extension(&mut self, _link: Link) {
        self.refuse_extension(refusal("link"));
    }

    fn updates(&self, _id: &str, _details: &Details) -> bool {
        false
    }

    fn keep_update(&mut self, _id: &str, _version: String, _needs_answer: bool) {}

    fn show_update(&mut self, _id: &str) {}

    /// Their code runs in a process of its own: a slow one does not hold Brume back.
    fn ask_extensions(&mut self) {}
}
