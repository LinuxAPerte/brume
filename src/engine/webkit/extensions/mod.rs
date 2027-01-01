//! The extensions without the engine, which has no function to run one on Linux. Their scripts and their styles go in the
//! pages of the sites that they ask for, each extension in a world of its own, and their background code runs in a hidden
//! view. `chrome.js` gives them the part of `chrome` that is known here.

mod hub;
mod own;
mod serve;
mod sites;

use std::{
    cell::{OnceCell, RefCell},
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    rc::Rc,
};

use gtk::glib;
use serde_json::{Map, Value, json};
use webkit::prelude::*;

use self::{
    hub::{Hub, Speaker},
    sites::Access,
};
pub(super) use self::{
    own::{Own, close_window, open_window, prepare, stays},
    serve::share,
};
use super::{environment::Environment, views::Page};
use crate::extensions::package::{LONGEST_TEXT, inside, object};

const SCHEME: &str = "chrome-extension";
const CHROME: &str = include_str!("chrome.js");

struct Extension {
    /// Also the name of its world and of its message handler.
    id: String,
    manifest: Map<String, Value>,
    /// Where its files are, and their names.
    folder: PathBuf,
    files: HashSet<String>,
    scripts: Vec<Script>,
    /// Those that its background code added, and what they put in the open pages.
    more: RefCell<Vec<Script>>,
    added: RefCell<Vec<(i64, webkit::UserScript)>>,
    placed: RefCell<Vec<Placed>>,
    config: Value,
    hub: Rc<Hub>,
    background: OnceCell<Option<webkit::WebView>>,
}

/// What the extension has in a page that can still open others.
struct Placed {
    page: i64,
    scripts: Vec<webkit::UserScript>,
    listener: glib::SignalHandlerId,
}

/// One entry of `content_scripts`.
struct Script {
    access: Access,
    javascript: Vec<String>,
    styles: Vec<String>,
    frames: webkit::UserContentInjectedFrames,
    time: webkit::UserScriptInjectionTime,
    /// Runs with the scripts of the page, without `chrome`, like in Chrome.
    is_of_page: bool,
}

thread_local! {
    // Never freed: the views of the background code would be dropped after the engine.
    static ALL: &'static RefCell<Vec<Rc<Extension>>> = Box::leak(Box::default());
}

fn all() -> Vec<Rc<Extension>> {
    ALL.with(|all| all.borrow().clone())
}

fn with_id(id: &str) -> Option<Rc<Extension>> {
    all().into_iter().find(|one| one.id == id)
}

fn of_address(address: &str) -> Option<Rc<Extension>> {
    all().into_iter().find(|one| hub::is_of(&one.id, address))
}

/// Starts the extension whose files are in this folder, for the next pages. What it stores goes in `storage`.
pub fn load(
    environment: &Environment,
    id: &str,
    folder: &Path,
    storage: PathBuf,
    language: &str,
) -> bool {
    unload(id);
    let Some(extension) = Extension::open(id, folder, storage, language).map(Rc::new) else {
        return false;
    };
    ALL.with(|all| all.borrow_mut().push(extension.clone()));
    extension.start(environment);
    for page in Page::all() {
        if let Some(contents) = page.contents().filter(|_| page.has_extensions.get()) {
            extension.enter(&page, &contents);
        }
    }
    true
}

/// The page on the screen keeps what it received until it is left.
pub fn unload(id: &str) {
    let Some(extension) = with_id(id) else {
        return;
    };
    ALL.with(|all| all.borrow_mut().retain(|one| one.id != id));
    extension.leave();
}

/// Another engine starts them again: they must not go on with the network of this one.
pub fn unload_all() {
    for one in all() {
        unload(&one.id);
    }
}

fn names(folder: &Path, start: &str, found: &mut HashSet<String>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = format!("{start}{}", entry.file_name().to_string_lossy());
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => names(&entry.path(), &format!("{name}/"), found),
            Ok(kind) if kind.is_file() => {
                found.insert(name);
            }
            _ => {}
        }
    }
}

impl Extension {
    fn open(id: &str, folder: &Path, storage: PathBuf, language: &str) -> Option<Self> {
        let manifest = object(&fs::read(folder.join("manifest.json")).ok()?)?;
        let mut files = HashSet::new();
        names(folder, "", &mut files);
        let is_new = !storage.exists();
        if is_new {
            fs::create_dir_all(storage.parent()?).ok()?;
            fs::write(&storage, "{}").ok()?;
        }
        let config = json!({
            "id": id, "manifest": manifest, "language": language, "isNew": is_new,
            "messages": messages(folder, &manifest, language),
        });
        let scripts = manifest.get("content_scripts").and_then(Value::as_array);
        let scripts = scripts.into_iter().flatten().filter_map(Script::read);
        Some(Self {
            scripts: scripts.collect(),
            more: RefCell::default(),
            added: RefCell::default(),
            placed: RefCell::default(),
            hub: Hub::new(id.to_owned(), storage, folder.to_owned(), &manifest),
            folder: folder.to_owned(),
            files,
            background: OnceCell::new(),
            config,
            id: id.to_owned(),
            manifest,
        })
    }

    /// Only a name that was in the checked file.
    fn file(&self, name: &str) -> Option<Vec<u8>> {
        let is_known = self.files.contains(name);
        is_known.then(|| fs::read(self.folder.join(name)).ok())?
    }

    fn text(&self, name: &str) -> Option<String> {
        let text = self
            .file(inside(name))
            .filter(|it| it.len() <= LONGEST_TEXT)?;
        Some(String::from_utf8_lossy(&text).replace("__MSG_@@extension_id__", &self.id))
    }

    /// `role` is `background`, `own` for its pages or `page` for those of the sites, and `door` the name of the handler.
    fn chrome(&self, role: &str, door: &str) -> String {
        let mut config = self.config.clone();
        config["role"] = role.into();
        config["door"] = door.into();
        format!("{}({config});", CHROME.trim_end())
    }

    fn enter(&self, page: &Rc<Page>, contents: &webkit::UserContentManager) {
        // Only the page itself receives it, before anything else of the extension.
        let secret = self.hub.prove(page.id.to_string());
        let mut scripts = vec![webkit::UserScript::for_world(
            &format!("globalThis.brumeProof = '{secret}';"),
            webkit::UserContentInjectedFrames::TopFrame,
            webkit::UserScriptInjectionTime::Start,
            &self.id,
            &[],
            &[],
        )];
        scripts.extend(self.scripts.iter().flat_map(|script| self.make(script)));
        for script in &scripts {
            contents.add_script(script);
        }
        self.enter_more(page.id, contents);
        contents.register_script_message_handler_with_reply(&self.id, Some(&self.id));
        let (hub, speaker) = (self.hub.clone(), Rc::downgrade(page));
        let listener = contents.connect_script_message_with_reply_received(
            Some(&self.id),
            move |_, message, reply| {
                if let Some(page) = speaker.upgrade() {
                    hub.receive(&Speaker::Page(page), message, reply);
                }
                true
            },
        );
        let page = page.id;
        self.placed.borrow_mut().push(Placed {
            page,
            scripts,
            listener,
        });
    }

    /// Nothing of it goes in the next pages, and its background code stops.
    fn leave(&self) {
        self.change_scripts(&[]);
        for placed in self.placed.take() {
            let Some(contents) = Page::with_id(placed.page).and_then(|page| page.contents()) else {
                continue;
            };
            for script in &placed.scripts {
                contents.remove_script(script);
            }
            contents.disconnect(placed.listener);
            contents.unregister_script_message_handler(&self.id, Some(&self.id));
        }
        for page in Page::all() {
            own::leave(&page, Some(&self.id));
        }
        if let Some(Some(web)) = self.background.get() {
            web.terminate_web_process();
        }
    }

    /// One place for all the scripts of the extension, prepared before the first of them.
    fn make(&self, script: &Script) -> Vec<webkit::UserScript> {
        let allowed: Vec<_> = script.access.allowed.iter().map(String::as_str).collect();
        let blocked: Vec<_> = script.access.blocked.iter().map(String::as_str).collect();
        let (frames, time) = (script.frames, script.time);
        let own = |text: &str, time| {
            webkit::UserScript::for_world(text, frames, time, &self.id, &allowed, &blocked)
        };
        let once = format!(
            "globalThis.chrome?.runtime || {}",
            self.chrome("page", &self.id)
        );
        let mut made = vec![own(&once, webkit::UserScriptInjectionTime::Start)];
        let texts = script.javascript.iter().filter_map(|name| self.text(name));
        made.extend(texts.map(|text| match script.is_of_page {
            true => webkit::UserScript::new(&text, frames, time, &allowed, &blocked),
            false => own(&text, time),
        }));
        made
    }

    fn enter_more(&self, page: i64, contents: &webkit::UserContentManager) {
        for made in self.more.borrow().iter().flat_map(|it| self.make(it)) {
            contents.add_script(&made);
            self.added.borrow_mut().push((page, made));
        }
    }

    /// Its background code chose other scripts, for the next pages. They only go where it may.
    fn change_scripts(&self, wanted: &[Value]) {
        for (page, made) in self.added.take() {
            if let Some(contents) = Page::with_id(page).and_then(|page| page.contents()) {
                contents.remove_script(&made);
            }
        }
        let scripts = wanted.iter().filter_map(Script::read);
        let may_go = |it: &mut Script| {
            let access = self.hub.access.as_ref();
            access.is_some_and(|mine| mine.keep(&mut it.access))
        };
        *self.more.borrow_mut() = scripts
            .filter_map(|mut it| may_go(&mut it).then_some(it))
            .collect();
        for page in Page::all() {
            if let Some(contents) = page.contents().filter(|_| page.has_extensions.get()) {
                self.enter_more(page.id, &contents);
            }
        }
    }

    fn dress(&self, contents: &webkit::UserContentManager) {
        for script in self.scripts.iter().chain(self.more.borrow().iter()) {
            let allowed: Vec<_> = script.access.allowed.iter().map(String::as_str).collect();
            let blocked: Vec<_> = script.access.blocked.iter().map(String::as_str).collect();
            for text in script.styles.iter().filter_map(|name| self.text(name)) {
                contents.add_style_sheet(&webkit::UserStyleSheet::new(
                    &text,
                    script.frames,
                    webkit::UserStyleLevel::Author,
                    &allowed,
                    &blocked,
                ));
            }
        }
    }
}

impl Script {
    /// `None` for one that has no site here: the engine takes an empty list for every page.
    fn read(entry: &Value) -> Option<Self> {
        let is = |key: &str, wanted: Value| entry.get(key) == Some(&wanted);
        let access = Access::new(
            &texts(entry.get("matches")),
            &texts(entry.get("exclude_matches")),
        )?;
        Some(Self {
            access,
            is_of_page: is("world", "MAIN".into()),
            javascript: texts(entry.get("js")),
            styles: texts(entry.get("css")),
            frames: match is("all_frames", true.into()) {
                true => webkit::UserContentInjectedFrames::AllFrames,
                false => webkit::UserContentInjectedFrames::TopFrame,
            },
            time: match is("run_at", "document_start".into()) {
                true => webkit::UserScriptInjectionTime::Start,
                false => webkit::UserScriptInjectionTime::End,
            },
        })
    }
}

fn texts(list: Option<&Value>) -> Vec<String> {
    let list = list.and_then(Value::as_array).into_iter().flatten();
    list.filter_map(Value::as_str).map(str::to_owned).collect()
}

/// The texts of `_locales`: those of the language of Brume, over those of the language that the author chose.
fn messages(folder: &Path, manifest: &Map<String, Value>, language: &str) -> Map<String, Value> {
    let default = manifest.get("default_locale").and_then(Value::as_str);
    let mut messages = Map::new();
    for language in [default, Some(language)].into_iter().flatten() {
        let is_name = language
            .bytes()
            .all(|it| it.is_ascii_alphanumeric() || it == b'_');
        let file = folder.join("_locales").join(language).join("messages.json");
        let file = is_name.then(|| fs::read(file).ok()).flatten();
        messages.extend(file.and_then(|file| object(&file)).unwrap_or_default());
    }
    messages
}

/// Puts the extensions in a new page. There are none in a bubble: their background code is outside, and would tell what it sees
/// through another connection.
pub(super) fn enter(page: &Rc<Page>, environment: &Environment) {
    let Some(contents) = page.contents().filter(|_| !environment.is_bubble()) else {
        return;
    };
    page.has_extensions.set(true);
    for extension in all() {
        extension.enter(page, &contents);
        extension.dress(&contents);
    }
}

/// Another page arrives in the view: the styles went away with the one before, and what the extension gave to its own page
/// must go too.
pub(super) fn dress(page: &Page, contents: &webkit::UserContentManager) {
    page.documents.take();
    own::leave_elsewhere(page);
    for extension in all().iter().filter(|_| page.has_extensions.get()) {
        extension.dress(contents);
    }
}
