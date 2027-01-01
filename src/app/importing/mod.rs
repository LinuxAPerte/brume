//! The assistant that brings the data of another browser, and what undoes its work.

mod passwords_file;

use std::{collections::BTreeSet, mem, thread};

use serde::Deserialize;
use serde_json::{Value, json};

use self::passwords_file::{PasswordSummary, ReadFile};
use super::App;
use crate::{
    clock,
    import::{
        self, Browser, Preview, ReadError, Source,
        extensions::Extension,
        journal::{AddedBookmark, CookieKey, Record},
    },
    privacy::blocker,
    storage::{bookmarks::Bookmark, settings::BookmarksBar},
};

#[derive(Deserialize)]
#[serde(
    tag = "step",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum ImportCommand {
    /// Looks for the browsers of the user.
    Start,
    Read {
        source: usize,
    },
    Confirm {
        sites: BTreeSet<String>,
        /// These sites stay signed in when Brume is closed.
        keep: bool,
    },
    ChoosePasswords,
    /// Erases the file of passwords that was just read.
    EraseFile,
    Undo {
        id: u32,
    },
    Close,
    ClearHistory,
}

#[derive(Default)]
enum Step {
    #[default]
    Closed,
    Sources {
        sources: Vec<Source>,
        failure: Option<(Source, ReadError)>,
    },
    Reading(Vec<Source>),
    Preview(Source, Preview),
    /// Waits for the engine, which receives the cookies.
    Adding(Box<(Record, Summary)>),
    Done(Summary),
}

#[derive(Default, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: u32,
    browser: Option<Browser>,
    bookmarks: usize,
    pages: usize,
    cookies: usize,
    /// Bookmarks, pages and cookies that Brume already had.
    known: usize,
    kept: usize,
    /// The other browser had a bar, and Brume did not propose its own yet.
    offers_bar: bool,
    /// Sites whose cookies the other browser protects.
    sign_in: Vec<String>,
    passwords: Option<PasswordSummary>,
    /// Those of the other browser that Brume can add.
    extensions: Vec<Extension>,
}

#[derive(Default)]
pub struct Importing {
    step: Step,
    revision: u64,
    file: Option<ReadFile>,
}

impl Importing {
    /// Changes each time the interface must be told. The preview can be long.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn set(&mut self, step: Step) {
        self.step = step;
        self.changed();
    }

    pub fn changed(&mut self) {
        self.revision += 1;
    }
}

impl App {
    pub(super) fn import_command(&mut self, command: ImportCommand) {
        match command {
            ImportCommand::Start => self.look_for_browsers(None),
            ImportCommand::Read { source } => self.read_browser(source),
            ImportCommand::Confirm { sites, keep } => self.confirm_import(sites, keep),
            ImportCommand::ChoosePasswords => self.choose_passwords(),
            ImportCommand::EraseFile => self.erase_passwords_file(),
            ImportCommand::Undo { id } => self.undo_import(id),
            ImportCommand::Close => {
                self.importing.file = None;
                self.importing.set(Step::Closed);
            }
            ImportCommand::ClearHistory => {
                if let Some(private) = &mut self.private
                    && private.history.clear().is_err()
                {
                    self.toast("save-failed");
                }
                self.importing.changed();
            }
        }
    }

    pub(super) fn import_state(&self) -> Value {
        let step = match &self.importing.step {
            Step::Closed => json!({ "name": "closed" }),
            Step::Sources { sources, failure } => {
                let failure = failure
                    .as_ref()
                    .map(|(source, error)| json!({ "browser": source.browser, "error": error }));
                json!({ "name": "sources", "sources": sources, "failure": failure })
            }
            Step::Reading(sources) => json!({ "name": "reading", "sources": sources }),
            Step::Preview(source, preview) => {
                json!({ "name": "preview", "source": source, "preview": preview })
            }
            Step::Adding(_) => json!({ "name": "adding" }),
            Step::Done(summary) => json!({ "name": "done", "summary": summary }),
        };
        let private = self.private.as_ref();
        let records: Vec<_> = private
            .iter()
            .flat_map(|private| private.journal.records().iter().rev())
            .map(|record| {
                json!({
                    "id": record.id,
                    "browser": record.browser,
                    "profile": record.profile,
                    "date": record.date,
                    "bookmarks": record.bookmarks.len(),
                    "pages": record.pages,
                    "cookies": record.cookies.len(),
                    "passwords": record.logins.len(),
                })
            })
            .collect();
        json!({
            "step": step,
            "records": records,
            "pages": private.map_or(0, |private| private.history.len()),
        })
    }

    fn look_for_browsers(&mut self, failure: Option<(Source, ReadError)>) {
        let sources = import::Roots::new(self.options.browsers_dir.as_deref())
            .map(|roots| import::find(&roots))
            .unwrap_or_default();
        self.importing.set(Step::Sources { sources, failure });
    }

    fn read_browser(&mut self, index: usize) {
        let Step::Sources { sources, .. } = &self.importing.step else {
            return;
        };
        let Some(source) = sources.get(index).cloned() else {
            return;
        };
        self.importing.set(Step::Reading(sources.clone()));
        let expected = self.importing.revision;
        let copies = self.paths.import.clone();
        let lists = self.blocker.folder().clone();
        let remote = self.queue.remote();
        thread::spawn(move || {
            let preview = import::read(&source, copies, clock::now() as i64).map(|found| {
                let trackers = blocker::tracker_hosts(&lists);
                Preview::new(found, |site| trackers.contains(site))
            });
            remote.run(move |app| {
                // The user may have closed the assistant meanwhile.
                if app.importing.revision != expected {
                    return;
                }
                match preview {
                    Ok(preview) => app.importing.set(Step::Preview(source, preview)),
                    Err(error) => app.look_for_browsers(Some((source, error))),
                }
            });
        });
    }

    fn confirm_import(&mut self, mut sites: BTreeSet<String>, keep: bool) {
        let Some(private) = &mut self.private else {
            return self.toast("private-data-failed");
        };
        let (source, preview) = match mem::take(&mut self.importing.step) {
            Step::Preview(source, preview) => (source, preview),
            step => return self.importing.step = step,
        };
        let known: BTreeSet<_> = preview.sites.iter().map(|row| &row.site).collect();
        sites.retain(|site| known.contains(site));
        let sign_in = if preview.has_cookies {
            Vec::new()
        } else {
            let sites = preview.sites.iter().filter(|row| sites.contains(&row.site));
            sites.map(|row| row.site.clone()).collect()
        };
        let found = preview.choose(&sites);
        let offered = found.bookmarks.len() + found.visits.len();

        let offers_bar = found.has_bar
            && !self.settings.bar_offered
            && self.settings.bookmarks_bar == BookmarksBar::Never;
        self.settings.bar_offered |= offers_bar;
        let bookmarks = found.bookmarks.into_iter().map(|bookmark| Bookmark {
            id: 0,
            title: bookmark.title,
            url: bookmark.url,
            folder: bookmark.folder,
        });
        let bookmarks = self.bookmarks.merge(bookmarks.collect());
        let mut record = Record {
            id: private.journal.next_id(),
            browser: Some(source.browser),
            profile: source.profile,
            date: clock::now() as i64,
            bookmarks: bookmarks
                .iter()
                .map(|bookmark| AddedBookmark {
                    title: bookmark.title.clone(),
                    url: bookmark.url.clone(),
                    folder: bookmark.folder.clone(),
                })
                .collect(),
            pages: found.visits.len(),
            ..Record::default()
        };
        if keep {
            let kept = &mut self.settings.kept_sites;
            record.sites = sites
                .into_iter()
                .filter(|site| kept.insert(site.clone()))
                .collect();
        }
        // First, so that an import that is interrupted can be undone.
        let written = private
            .journal
            .write(record.clone())
            .and_then(|()| private.history.add(record.id, found.visits));
        let Ok(pages) = written else {
            self.revert(&record);
            self.importing.set(Step::Closed);
            return self.toast("save-failed");
        };
        record.pages = pages;
        self.save_bookmarks();
        self.save_settings();

        let cookies = found.cookies.unwrap_or_default();
        let summary = Summary {
            id: record.id,
            browser: record.browser,
            bookmarks: record.bookmarks.len(),
            pages,
            known: offered + cookies.len() - record.bookmarks.len() - pages,
            kept: record.sites.len(),
            offers_bar,
            sign_in,
            extensions: found.extensions,
            ..Summary::default()
        };
        self.importing
            .set(Step::Adding(Box::new((record, summary))));
        let queue = self.queue.clone();
        let started = self.blocker.control().map(|view| {
            view.add_cookies(cookies, move |added| {
                queue.then(move |app| app.end_import(added));
            })
        });
        if !matches!(started, Some(Ok(()))) {
            self.end_import(Vec::new());
        }
    }

    /// Also called when the engine stops before it has answered.
    pub(super) fn end_import(&mut self, cookies: Vec<CookieKey>) {
        let (mut record, mut summary) = match mem::take(&mut self.importing.step) {
            Step::Adding(work) => *work,
            step => return self.importing.step = step,
        };
        summary.cookies = cookies.len();
        summary.known -= cookies.len();
        record.cookies = cookies;
        self.write_record(record);
        self.importing.set(Step::Done(summary));
    }

    fn write_record(&mut self, record: Record) {
        if let Some(private) = &mut self.private
            && private.journal.write(record).is_err()
        {
            self.toast("save-failed");
        }
    }

    fn undo_import(&mut self, id: u32) {
        let Some(private) = &mut self.private else {
            return;
        };
        let records = private.journal.records();
        let Some(record) = records.iter().find(|record| record.id == id).cloned() else {
            return;
        };
        if !record.cookies.is_empty() {
            let removed = self
                .blocker
                .control()
                .map(|view| view.remove_cookies(record.cookies.clone()));
            if !matches!(removed, Some(Ok(()))) {
                return self.toast("undo-failed");
            }
        }
        let undone = private
            .vault
            .remove(&record.logins)
            .and_then(|()| private.history.remove_import(id));
        if undone.is_err() {
            return self.toast("undo-failed");
        }
        self.revert(&record);
        self.save_bookmarks();
        self.save_settings();
        if let Some(private) = &mut self.private
            && private.journal.remove(id).is_err()
        {
            self.toast("save-failed");
        }
        self.importing.set(Step::Closed);
        self.vault_changed();
        self.toast("import-undone");
    }

    /// Takes back what an import added in memory. A bookmark that was changed since stays.
    fn revert(&mut self, record: &Record) {
        for added in &record.bookmarks {
            let same = self.bookmarks.items().iter().find(|bookmark| {
                (&bookmark.url, &bookmark.folder, &bookmark.title)
                    == (&added.url, &added.folder, &added.title)
            });
            if let Some(id) = same.map(|bookmark| bookmark.id) {
                let removed = self.bookmarks.remove(id);
                self.forget_icon(removed);
            }
        }
        for site in &record.sites {
            self.settings.kept_sites.remove(site);
        }
    }
}
