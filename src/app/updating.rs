//! Brings the new versions of Brume: the requests of `updates` leave from the hidden page of the blocker, like those of
//! the filter lists, so that the proxy of the Mullvad mode applies to them.

use serde::Deserialize;
use serde_json::{Value, json};
use url::Url;

use super::{App, session::Offer, tab::Kind};
use crate::{
    engine::environment::Environment,
    updates::{Fetch, Fetched},
};

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "kebab-case")]
pub enum UpdateCommand {
    CheckUpdates,
    InstallUpdate,
    PostponeUpdate,
    RestartToUpdate,
    OpenUpdatePage,
    AnswerOffer { offer: Offer, accepts: bool },
}

impl App {
    pub(super) fn update_command(&mut self, command: UpdateCommand) {
        match command {
            UpdateCommand::CheckUpdates => {
                let request = self.updates.search();
                self.fetch(request);
            }
            UpdateCommand::InstallUpdate if self.updates.can_install => {
                self.updates.is_postponed = false;
                let request = self.updates.download();
                self.fetch(request);
            }
            UpdateCommand::InstallUpdate | UpdateCommand::OpenUpdatePage => {
                let page = self.updates.page().and_then(|page| Url::parse(&page).ok());
                if let Some(page) = page {
                    self.go(&page, true, false);
                }
            }
            UpdateCommand::PostponeUpdate => self.updates.is_postponed = true,
            UpdateCommand::RestartToUpdate if self.updates.is_ready() => {
                self.updates.restarts = true;
                self.request_exit();
            }
            UpdateCommand::RestartToUpdate => {}
            UpdateCommand::AnswerOffer { offer, accepts } => self.answer_offer(offer, accepts),
        }
    }

    /// Windows corrects the engine by itself, but this one stays the former one until it starts again.
    pub(super) fn listen_to_newer_engines(&mut self, environment: &Environment) {
        self.updates.engine_waits = false;
        let queue = self.queue.clone();
        environment.on_newer_version(move || queue.then(App::find_newer_engine));
    }

    pub(super) fn find_newer_engine(&mut self) {
        self.updates.engine_waits = true;
    }

    pub(super) fn look_for_version_if_due(&mut self) {
        if self.settings.update_check && !self.options.is_demo && self.updates.is_due() {
            let request = self.updates.search();
            self.fetch(request);
        }
    }

    pub(super) fn version_answered(&mut self, answer: Fetched) {
        let request = self.updates.follow(answer);
        self.fetch(request);
    }

    /// The hidden page is there again.
    pub(super) fn resume_update(&mut self) {
        let request = self.updates.resume();
        self.fetch(request);
    }

    fn fetch(&mut self, request: Option<Fetch>) {
        let Some(request) = request else { return };
        match self.blocker.can_ask() {
            Some(true) if !self.options.is_demo => {
                let mut message = json!(request);
                message["op"] = "fetch".into();
                self.blocker.ask(&message, None);
            }
            _ if self.blocker.has_failed() || self.options.is_demo => self.updates.give_up(),
            _ => self.updates.hold(),
        }
    }

    /// The card is never above a film, and the settings say the same without it.
    pub(super) fn shows_update(&self) -> bool {
        let active = self.tabs.active();
        self.updates.has_news()
            && !self.updates.is_postponed
            && !self.is_fullscreen()
            && active.is_none_or(|tab| tab.kind != Kind::Settings)
    }

    pub(super) fn update_state(&self) -> Value {
        let mut state = self.updates.state();
        state["isShown"] = self.shows_update().into();
        state
    }

    /// The folder of a version that waits for the end of this one.
    #[cfg(windows)]
    pub(super) fn version_to_install(&self) -> Option<std::path::PathBuf> {
        let is_ready = self.updates.is_ready();
        is_ready.then(|| self.updates.folder.clone())
    }
}
