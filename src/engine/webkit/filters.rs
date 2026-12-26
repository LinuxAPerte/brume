//! The rules that WebKit applies by itself to the requests of the pages.

use std::{cell::RefCell, collections::BTreeSet, path::Path, rc::Rc};

use gtk::{gio, glib};
use serde_json::{Value, json};
use url::Url;

use super::{https_only, views::Page};
use crate::{
    engine::{ViewClient, ViewEvent},
    platform::{Error, Result, hash::sha256, process},
    privacy::{https::is_local, links, site::site_of},
};

/// Which rules a page has now.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Applied {
    ads: bool,
    https: bool,
}

/// What the user chose, as the browser writes it for the blocker.
#[derive(Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Choices {
    blocking: bool,
    /// Sites without blocker.
    unblocked: BTreeSet<String>,
    /// Empty when the links are left as they are.
    parameters: Vec<String>,
    /// Sites that may do without encryption, or nothing when every site may.
    http_sites: Option<BTreeSet<String>>,
}

#[derive(Default)]
pub(super) struct Filters {
    choices: RefCell<Choices>,
    ads: RefCell<Option<webkit::UserContentFilter>>,
    https: RefCell<Option<webkit::UserContentFilter>>,
    /// Where the engine keeps the compiled rules.
    store: RefCell<Option<webkit::UserContentFilterStore>>,
    /// Receives the messages of the blocker.
    listener: RefCell<Option<Rc<dyn ViewClient>>>,
}

impl Filters {
    pub fn listen(&self, client: Rc<dyn ViewClient>) {
        self.listener.replace(Some(client));
    }

    pub fn send(&self, message: &Value) {
        let listener = self.listener.borrow().clone();
        if let Some(listener) = listener {
            listener.event(ViewEvent::Message(message.to_string()));
        }
    }

    pub fn page_blocked(&self, page: &Page, address: &str) {
        self.send(&json!({
            "event": "blocked",
            "requests": [{ "tab": page.id, "rule": 0, "address": address, "page": true }],
        }));
    }

    /// Compiles the rules of `file`, or finds them again from the last start. Then calls `done`.
    pub fn load(self: &Rc<Self>, file: &Path, done: impl FnOnce(Result<()>) + 'static) {
        let (is_empty, name) = match (std::fs::metadata(file), fingerprint(file)) {
            (Ok(rules), Ok(name)) => (rules.len() <= 2, name),
            (Err(error), _) | (_, Err(error)) => return done(Err(error.into())),
        };
        // The compiled rules are found again as long as neither the rules nor the engine change.
        let compiled = file.with_file_name("compiled");
        let folder = compiled.join(name);
        if !folder.exists() {
            let _ = std::fs::remove_dir_all(&compiled);
        }
        let (filters, file) = (self.clone(), file.to_owned());
        glib::spawn_future_local(async move {
            let store = webkit::UserContentFilterStore::new(&folder.to_string_lossy());
            // Before the first lists arrive, there is nothing to compile.
            let ads = if is_empty {
                Ok(None)
            } else {
                compile(&store, "ads", &file).await.map(Some)
            };
            done(match ads {
                Ok(ads) => {
                    // Added again to every page, with the new rules.
                    for page in Page::all() {
                        filters.leave(&page);
                    }
                    filters.ads.replace(ads);
                    filters.apply_everywhere();
                    filters.store.replace(Some(store));
                    Ok(())
                }
                Err(error) => Err(error),
            });
            // The window does not wait for it.
            std::thread::spawn(process::give_memory_back);
        });
    }

    /// Calls `done` once every page follows the new choices.
    pub fn choose(self: &Rc<Self>, choices: Choices, done: impl FnOnce(Result<()>) + 'static) {
        let sites = choices.http_sites.clone();
        let old = self.choices.replace(choices).http_sites;
        self.apply_everywhere();
        let is_ready = self.https.borrow().is_some() && old == sites;
        let (Some(sites), false) = (sites, is_ready) else {
            return done(Ok(()));
        };
        let Some(store) = self.store.borrow().clone() else {
            return done(Err(Error::new("the filters are not loaded")));
        };
        let filters = self.clone();
        glib::spawn_future_local(async move {
            let rules = https_only::rules(&sites);
            done(save(&store, "https", &rules).await.map(|filter| {
                // Otherwise the user has chosen again since.
                if filters.choices.borrow().http_sites.as_ref() == Some(&sites) {
                    Page::all().iter().for_each(|page| filters.leave(page));
                    filters.https.replace(Some(filter));
                    filters.apply_everywhere();
                }
            }));
        });
    }

    fn apply_everywhere(&self) {
        for page in Page::all() {
            let address = webkit::prelude::WebViewExt::uri(&page.web);
            self.apply(&page, address.as_deref().unwrap_or_default());
        }
    }

    /// Gives a page the rules that suit the site which it is about to open.
    pub fn apply(&self, page: &Page, address: &str) {
        let url = Url::parse(address).ok();
        let site = url.as_ref().and_then(site_of).unwrap_or_default();
        let choices = self.choices.borrow();
        let wanted = Applied {
            ads: choices.blocking && !choices.unblocked.contains(&site),
            https: choices.http_sites.is_some(),
        };
        let Some(contents) = page.contents() else {
            return;
        };
        let known = page.applied.replace(wanted);
        for (is_wanted, was_there, filter) in [
            (wanted.ads, known.ads, &self.ads),
            (wanted.https, known.https, &self.https),
        ] {
            match &*filter.borrow() {
                Some(filter) if is_wanted && !was_there => contents.add_filter(filter),
                Some(filter) if was_there && !is_wanted => contents.remove_filter(filter),
                _ => {}
            }
        }
    }

    /// Tells whether the rule of `https_only` stops this address.
    pub fn wants_encryption(&self, address: &str) -> bool {
        let Some(url) = Url::parse(address)
            .ok()
            .filter(|url| url.scheme() == "http")
        else {
            return false;
        };
        let choices = self.choices.borrow();
        let is_spared = |sites: &BTreeSet<_>| site_of(&url).is_some_and(|it| sites.contains(&it));
        !is_local(&url) && choices.http_sites.as_ref().is_some_and(|it| !is_spared(it))
    }

    fn leave(&self, page: &Page) {
        if let Some(contents) = page.contents() {
            contents.remove_all_filters();
        }
        page.applied.set(Applied::default());
    }

    /// The same address without what follows people, if there is something to remove.
    pub fn clean(&self, address: &str) -> Option<String> {
        if self.choices.borrow().parameters.is_empty() {
            return None;
        }
        let url = Url::parse(address).ok()?;
        let cleaned = links::clean(&url);
        (cleaned != url).then(|| cleaned.into())
    }
}

/// The file is read in pieces: it is as large as all the lists together.
fn fingerprint(rules: &Path) -> std::io::Result<String> {
    let rules = sha256(std::fs::File::open(rules)?)?;
    let engine = (
        webkit::functions::major_version(),
        webkit::functions::minor_version(),
    );
    Ok(format!("{}-{}-{rules}", engine.0, engine.1))
}

async fn compile(
    store: &webkit::UserContentFilterStore,
    name: &str,
    file: &Path,
) -> Result<webkit::UserContentFilter> {
    if let Ok(filter) = store.load_future(name).await {
        return Ok(filter);
    }
    save(store, name, &glib::Bytes::from_owned(std::fs::read(file)?)).await
}

async fn save(
    store: &webkit::UserContentFilterStore,
    name: &str,
    rules: &glib::Bytes,
) -> Result<webkit::UserContentFilter> {
    store
        .save_future(name, rules)
        .await
        .map_err(
            |error: glib::Error| match error.kind::<gio::IOErrorEnum>() {
                Some(_) => Error::from(error),
                None => Error::new(format!("the filters are refused: {error}")),
            },
        )
}
