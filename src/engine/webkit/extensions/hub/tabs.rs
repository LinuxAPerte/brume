//! What the extension sees of the tabs, and what its background code does in the pages of its sites.

use std::{fs, rc::Rc};

use gtk::gio;
use serde_json::{Value, json};
use webkit::{javascriptcore as jsc, prelude::*};

use super::{super::super::views::Page, Answer, Hub, is_of, origin};
use crate::extensions::package::inside;

impl Hub {
    /// What is told of who speaks.
    pub(super) fn sender(&self, key: &str) -> Value {
        let frames = self.frames.borrow();
        let mut sender = json!({ "id": self.id });
        if let Some(frame) = frames.get(key) {
            if !frame.url.is_empty() {
                sender["url"] = frame.url.as_str().into();
                sender["origin"] = origin(&frame.url).into();
            }
            if let Some(page) = frame.tab.and_then(Page::with_id) {
                sender["tab"] = self.describe(&page);
                sender["frameId"] = frame.number.into();
            }
        }
        sender
    }

    pub(super) fn describe(&self, page: &Page) -> Value {
        let url = page.address();
        let is_shown = page.web.is_mapped();
        let mut tab = json!({
            "id": page.id,
            "active": is_shown, "highlighted": is_shown, "windowId": 1, "index": 0, "incognito": false,
            "status": if page.web.is_loading() { "loading" } else { "complete" },
        });
        if self.sees_tabs || self.may_enter(&url) || is_of(&self.id, &url) {
            tab["url"] = url.into();
            tab["title"] = page.web.title().unwrap_or_default().as_str().into();
        }
        tab
    }

    pub(super) fn may_enter(&self, address: &str) -> bool {
        self.access.as_ref().is_some_and(|it| it.has(address))
    }

    pub(super) fn pages() -> impl Iterator<Item = Rc<Page>> {
        let all = Page::all().into_iter();
        all.filter(|page| page.has_extensions.get())
    }

    /// Runs a script in the page that the background code names, in its own world or in the one of the page.
    pub(super) fn run(&self, said: &Value, answer: Answer) {
        let Some(page) = self.page(said) else {
            return answer.refuse("Cannot access contents of the page.");
        };
        let is_of_page = said["world"] == "MAIN";
        let world = (!is_of_page).then_some(&*self.id);
        let done = move |result: Result<jsc::Value, _>| match result {
            Ok(value) => {
                let text = value.to_json(0).unwrap_or_default();
                answer.give(serde_json::from_str(&text).unwrap_or(Value::Null));
            }
            Err(error) => answer.refuse(&format!("{error}")),
        };
        let (code, stop) = (self.text(said), gio::Cancellable::NONE);
        page.web.evaluate_javascript(&code, world, None, stop, done);
    }

    /// The page that the background code names, when it asked for its site. Without a name, it is the one on screen.
    pub(super) fn page(&self, said: &Value) -> Option<Rc<Page>> {
        let mut pages = Self::pages();
        let page = pages.find(|page| match said["tab"].as_i64() {
            Some(tab) => page.id == tab,
            None => page.web.is_mapped(),
        });
        page.filter(|page| self.may_enter(&page.address()))
    }

    fn text(&self, said: &Value) -> String {
        let files = said["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str);
        // Its own checked files, never a way out of their folder.
        let files = files
            .map(inside)
            .filter(|name| !name.split('/').any(|part| part == ".."));
        let files = files.filter_map(|name| fs::read_to_string(self.folder.join(name)).ok());
        let code = said["code"].as_str().map(str::to_owned);
        files.chain(code).collect::<Vec<_>>().join("\n")
    }

    /// Only for the sites of this page, and until the next one: the engine keeps a style for the whole view.
    pub(super) fn add_style(&self, page: &Page, said: &Value) {
        let frames = self.frames.borrow();
        let sites = frames.values().filter(|frame| frame.tab == Some(page.id));
        let sites = sites.filter(|frame| self.may_enter(&frame.url));
        let sites = sites.filter_map(|frame| {
            let url = url::Url::parse(&frame.url).ok()?;
            Some(format!("{}://{}/*", url.scheme(), url.host_str()?))
        });
        let sites: Vec<_> = sites.collect();
        let (Some(contents), false) = (page.contents(), sites.is_empty()) else {
            return;
        };
        let level = match said["isUser"] == true {
            true => webkit::UserStyleLevel::User,
            false => webkit::UserStyleLevel::Author,
        };
        let sites: Vec<_> = sites.iter().map(String::as_str).collect();
        contents.add_style_sheet(&webkit::UserStyleSheet::new(
            &self.text(said),
            webkit::UserContentInjectedFrames::AllFrames,
            level,
            &sites,
            &[],
        ));
    }
}
