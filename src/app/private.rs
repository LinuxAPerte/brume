//! The encrypted data of the user: passwords, imported history and record of the imports.

use std::{io, path::PathBuf, thread};

use serde::Deserialize;
use serde_json::{Value, json};

use super::{App, kept_groups, lifecycle::Phase, session};
use crate::{
    engine::fill::{Filling, Outcome},
    import::journal::Journal,
    platform::hello::{self, Answer},
    storage::{
        history::History,
        vault::{NewLogin, Password, Vault, origin_for},
    },
};

/// Number of pages suggested in the address bar.
const SUGGESTIONS: usize = 5;

pub struct Private {
    pub vault: Vault,
    pub history: History,
    pub journal: Journal,
}

#[derive(Clone)]
pub struct PrivatePaths {
    pub vault: PathBuf,
    pub history: PathBuf,
    pub journal: PathBuf,
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum VaultCommand {
    /// Writes a login in the current page.
    Fill {
        id: u32,
    },
    /// `reason` is what Windows shows.
    Reveal {
        id: u32,
        reason: String,
    },
    Remove {
        id: u32,
    },
    /// A login typed by the user. The one with the same name on this site gets its password.
    Keep {
        site: String,
        username: String,
        password: Password,
    },
}

impl App {
    /// Decrypts the files on another thread: the window does not wait for them.
    pub(super) fn load_private_data(&self) {
        let paths = self.paths.private.clone();
        let groups = (self.settings.keep_groups).then(|| self.paths.groups.clone());
        let open_tabs = self.paths.session.clone();
        let reopens = self.settings.reopen_tabs;
        let is_read = reopens || self.settings.offer_reopen;
        let remote = self.queue.remote();
        #[cfg(not(windows))]
        let safe_remote = self.queue.remote();
        thread::spawn(move || {
            let former = if is_read {
                session::read(&open_tabs)
            } else {
                Default::default()
            };
            let load = || -> io::Result<Private> {
                Ok(Private {
                    vault: Vault::load(paths.vault)?,
                    history: History::load(paths.history)?,
                    journal: Journal::load(paths.journal)?,
                })
            };
            let loaded = load();
            let groups = groups.map_or_else(|| Ok(Vec::new()), |path| kept_groups::read(&path));
            remote.run(move |app| {
                app.private_failed = loaded.is_err();
                app.private = loaded.ok();
                app.kept_groups = groups.ok();
                if app.engine.phase != Phase::Leaving {
                    // After a sudden stop, one of these pages may be the reason: the user chooses.
                    let is_offered = !(reopens && former.is_whole);
                    let offered = is_offered.then(|| former.addresses.clone());
                    app.session = Some(session::Session::new(
                        open_tabs,
                        offered.unwrap_or_default(),
                    ));
                    if !is_offered {
                        app.find_the_tabs_again(former);
                    }
                }
                app.vault_changed();
                app.importing.changed();
                app.count_the_day();
            });
            #[cfg(not(windows))]
            Self::look_for_safe_place(&safe_remote);
        });
    }

    pub(super) fn vault_changed(&mut self) {
        self.vault_revision += 1;
    }

    pub(super) fn vault_state(&self) -> Value {
        let vault = self.private.as_ref().map(|private| &private.vault);
        json!({
            "logins": vault.map(Vault::logins).unwrap_or_default(),
            // The file is there, but Windows refuses to read it.
            "hasFailed": self.private_failed,
            "wasDamaged": vault.is_some_and(|vault| vault.was_damaged),
        })
    }

    pub(super) fn vault_command(&mut self, command: VaultCommand) {
        match command {
            VaultCommand::Fill { id } => self.fill(id),
            VaultCommand::Reveal { id, reason } => self.reveal(id, &reason),
            VaultCommand::Remove { id } => {
                let removed = self
                    .private
                    .as_mut()
                    .map(|private| private.vault.remove(&[id]));
                if !matches!(removed, Some(Ok(()))) {
                    self.toast("save-failed");
                }
                self.vault_changed();
            }
            VaultCommand::Keep {
                site,
                username,
                password,
            } => self.keep_login(&site, username, password),
        }
    }

    fn keep_login(&mut self, site: &str, username: String, password: Password) {
        let address = match site.trim() {
            site if site.contains("://") => site.to_owned(),
            site => format!("https://{site}"),
        };
        let Some(origin) = origin_for(&address).filter(|_| !password.text().is_empty()) else {
            return self.toast("site-refused");
        };
        let login = NewLogin {
            origin,
            username,
            password,
        };
        let kept = self
            .private
            .as_mut()
            .map(|private| private.vault.keep(login));
        self.toast(if matches!(kept, Some(Ok(()))) {
            "login-kept"
        } else {
            "save-failed"
        });
        self.vault_changed();
    }

    pub(super) fn search_history(&self, text: &str) {
        let pages = self
            .private
            .iter()
            .flat_map(|private| private.history.search(text, SUGGESTIONS));
        self.send(&json!({
            "type": "history",
            "text": text,
            "pages": pages.collect::<Vec<_>>(),
        }));
    }

    fn read_password(&self, id: u32) -> Option<Password> {
        self.private.as_ref()?.vault.password(id).ok()
    }

    fn fill(&mut self, id: u32) {
        let vault = self.private.as_ref().map(|private| &private.vault);
        let login = vault.and_then(|vault| vault.logins().iter().find(|login| login.id == id));
        let Some(login) = login.cloned() else { return };
        let Some(password) = self.read_password(id) else {
            // The panel is closed, and the page is all that is left.
            self.focus_view();
            return self.toast("private-data-failed");
        };
        // Before the page can react to its new content.
        self.seal_login(&login.origin, &login.username, password.text());
        let view = self
            .tabs
            .active()
            .filter(|tab| tab.shows_page())
            .and_then(|tab| tab.view.as_ref());
        let Some(view) = view else { return };
        let queue = self.queue.clone();
        let filling = Filling {
            origin: login.origin,
            username: login.username,
            password,
        };
        // The engine compares the origins: the address known here can be the one of the previous page.
        view.fill(filling, move |outcome| {
            queue.then(move |app| match outcome {
                Outcome::Filled => {}
                Outcome::NameOnly => app.toast("fill-name-only"),
                Outcome::NoForm => app.toast("fill-no-form"),
                Outcome::Unsafe => app.toast("fill-unsafe"),
                Outcome::OtherSite => app.toast("fill-other-site"),
            });
        });
        self.focus_view();
    }

    fn reveal(&self, id: u32, reason: &str) {
        let remote = self.queue.remote();
        hello::ask(&self.window, reason, move |answer| {
            remote.run(
                move |app| match revealed(answer, || app.read_password(id)) {
                    Ok(Some(password)) => app.send(&json!({
                        "type": "password",
                        "id": id,
                        "text": password.text(),
                    })),
                    Ok(None) => {}
                    Err(code) => app.toast(code),
                },
            );
        });
    }
}

/// The password is not even read when Windows does not recognise the user. The error is a message to show.
fn revealed(
    answer: Answer,
    read: impl FnOnce() -> Option<Password>,
) -> Result<Option<Password>, &'static str> {
    match answer {
        Answer::Verified => read().map(Some).ok_or("private-data-failed"),
        Answer::Refused => Ok(None),
        Answer::Unavailable => Err("hello-unavailable"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_is_only_read_for_a_recognised_user() {
        for answer in [Answer::Refused, Answer::Unavailable] {
            let read = || panic!("the password was read");
            assert!(!matches!(revealed(answer, read), Ok(Some(_))));
        }
        let read = || Some(Password::new("secret".into()));
        let password = revealed(Answer::Verified, read).unwrap().unwrap();
        assert_eq!(password.text(), "secret");
        assert!(revealed(Answer::Verified, || None).is_err());
    }
}
