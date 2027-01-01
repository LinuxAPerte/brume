//! Stands for the hidden page of the blocker: receives the same messages and sends the same answers, but
//! the rules are applied by WebKit itself.

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use gtk::glib;
use serde_json::{Value, json};
use webkit::prelude::*;

use super::{
    downloads::{self, Answer},
    environment::Environment,
    filters::{Choices, Filters},
    look, reading,
    requests::stays_behind,
    view::WORLD,
    views::Page,
};
use crate::{
    engine::ViewClient,
    platform::{Error, Result},
    updates::{Fetch, is_from_github},
};

/// Name of the handler that receives what `content.js` found.
const HANDLER: &str = "elements";
/// The functions of an extension that these scripts call. The engine does not show the closed parts of a page.
const BRIDGE: &str = "const chrome = {
  runtime: {
    sendMessage: async (message) => webkit.messageHandlers.elements.postMessage(JSON.stringify(message)),
    onMessage: { addListener() {} },
    connect: ({ name }) => ({
      onDisconnect: { addListener() {} },
      postMessage: (message) => chrome.runtime.sendMessage({ event: name, ...message }),
    }),
  },
  dom: { openOrClosedShadowRoot: (node) => node.shadowRoot },
};";
const CONTENT: &str = include_str!("../../privacy/blocker/extension/content.js");
const LINKS: &str = include_str!("../../privacy/blocker/extension/links.js");
const WORK: &str = include_str!("../../privacy/blocker/extension/work.js");
/// Tells which site was pressed: the engine does not say from which frame a link or a menu comes.
const PRESSES: &str = include_str!("presses.js");
/// Tells that a password was sent.
const SIGNING: &str = include_str!("signing.js");
const MAX_LIST_SIZE: usize = 20_000_000;

pub(super) struct Blocker {
    environment: Environment,
    /// Where the lists arrive, once the rules are loaded.
    folder: RefCell<PathBuf>,
}

#[derive(serde::Deserialize)]
struct List {
    name: String,
    address: String,
}

impl Blocker {
    pub fn new(environment: Environment, client: Rc<dyn ViewClient>) -> Rc<Self> {
        environment.filters().listen(client);
        Rc::new(Self {
            environment,
            folder: RefCell::default(),
        })
    }

    fn send(&self, message: &Value) {
        self.environment.filters().send(message);
    }

    pub fn load(&self, folder: &Path, done: impl FnOnce(Result<String>) + 'static) {
        self.folder.replace(folder.to_owned());
        let filters = self.environment.filters();
        filters.load(&folder.join("rules.json"), move |loaded| {
            done(loaded.map(|()| "webkit".to_owned()));
        });
    }

    fn configured(&self, result: Result<()>) {
        self.send(&match result {
            Ok(()) => json!({ "event": "configured" }),
            Err(error) => {
                json!({ "event": "error", "op": "configure", "text": error.message() })
            }
        });
    }

    /// The hidden page would be opening.
    pub fn start(&self) {
        self.send(&json!({ "event": "ready" }));
    }

    pub fn receive(self: &Rc<Self>, message: &str) {
        let Ok(message) = serde_json::from_str::<Value>(message) else {
            return;
        };
        match message["op"].as_str() {
            Some("configure") => match serde_json::from_value::<Choices>(message) {
                Ok(choices) => {
                    let blocker = self.clone();
                    let done = move |result| blocker.configured(result);
                    self.environment.filters().choose(choices, done);
                }
                Err(error) => self.configured(Err(Error::new(error.to_string()))),
            },
            Some("tabs") => {
                let ids: Vec<_> = Page::all().iter().map(|page| page.id).collect();
                self.send(&json!({ "event": "tabs", "ids": ids }));
            }
            Some("hide") => hide(&message),
            Some("look") => {
                if let Some(page) = message["tab"].as_i64().and_then(Page::with_id) {
                    let blocker = self.clone();
                    let turn = message["turn"].as_u64().unwrap_or_default() as u32;
                    look::look(&page, turn, move |seen| blocker.send(&seen));
                }
            }
            Some("read") => {
                if let Some(page) = message["tab"].as_i64().and_then(Page::with_id) {
                    let blocker = self.clone();
                    reading::read(&page, message["turn"].clone(), move |answer| {
                        blocker.send(answer);
                    });
                }
            }
            Some("update") => {
                let lists = serde_json::from_value(message["lists"].clone()).unwrap_or_default();
                self.update(lists);
            }
            Some("fetch") => {
                if let Ok(request) = serde_json::from_value(message) {
                    self.fetch(request);
                }
            }
            // Nothing is ever sent to VirusTotal from here.
            Some("ask") => {
                self.send(&json!({
                    "event": "answer", "id": message["id"], "status": 0, "text": "",
                }));
            }
            _ => {}
        }
    }

    /// Lets a page tell which of its elements the lists could hide.
    pub fn observe(page: &Rc<Page>, filters: &Rc<Filters>) {
        let Some(contents) = page.contents() else {
            return;
        };
        contents.add_script(&webkit::UserScript::for_world(
            &format!("{BRIDGE}\n{CONTENT}\n{LINKS}\n{WORK}\n{PRESSES}\n{SIGNING}"),
            webkit::UserContentInjectedFrames::AllFrames,
            webkit::UserScriptInjectionTime::Start,
            WORLD,
            &["http://*/*", "https://*/*"],
            &[],
        ));
        contents.register_script_message_handler(HANDLER, Some(WORLD));
        let (page, filters) = (Rc::downgrade(page), filters.clone());
        contents.connect_script_message_received(Some(HANDLER), move |_, found| {
            let Ok(mut found) = serde_json::from_str::<Value>(&found.to_str()) else {
                return;
            };
            let Some(page) = page.upgrade() else {
                return;
            };
            found["tab"] = page.id.into();
            if found["event"] == "pressed" {
                return page.press(serde_json::from_value(found).ok());
            }
            if found["event"] == "link" {
                page.press(None);
                return filters.send(&found);
            }
            if found["event"] == "worked" || found["event"] == "sent" {
                // `look.rs` follows the frames itself, and `signing.js` only speaks for the page.
                found["isSignIn"] = true.into();
                found["frame"] = 0.into();
                return filters.send(&found);
            }
            let Some(site) = found["address"].as_str().and_then(site_of) else {
                return;
            };
            found["event"] = "elements".into();
            found["frame"] = page.number_of(site).into();
            filters.send(&found);
        });
    }

    /// Answers for the link that the user opens in a tab, when `links.js` left it. The engine would open it in the
    /// same tab, or let the new page hold this one.
    pub fn open_tab(
        page: &Page,
        filters: &Filters,
        decision: &webkit::NavigationPolicyDecision,
    ) -> Option<()> {
        let mut action = decision.navigation_action()?;
        let is_link = action.navigation_type() == webkit::NavigationType::LinkClicked;
        let is_behind =
            stays_behind(&mut action).filter(|_| is_link && action.is_user_gesture())?;
        let press = page.take_press();
        if press.saves {
            return None;
        }
        let address = action.request()?.uri()?;
        decision.ignore();
        // What the link asks for is not known: the new page never holds nor sees the one it comes from.
        filters.send(&json!({
            "event": "link", "tab": page.id, "address": address.as_str(), "text": "",
            "from": press.origin, "isInFront": !is_behind,
        }));
        Some(())
    }

    /// The lists travel like the pages, through the same proxy.
    fn update(self: &Rc<Self>, lists: Vec<List>) {
        let blocker = self.clone();
        glib::spawn_future_local(async move {
            let mut failed = 0;
            for List { name, address } in lists {
                let Some(text) = blocker.download(&name, &address).await else {
                    failed += 1;
                    continue;
                };
                // Lists may be made of several files next to the first one.
                for part in parts(&text) {
                    let next = url::Url::parse(&address).and_then(|url| url.join(part));
                    let is_received = match next {
                        Ok(next) => blocker
                            .download(&format!("{name}-{part}"), next.as_str())
                            .await
                            .is_some(),
                        Err(_) => false,
                    };
                    if !is_received {
                        failed += 1;
                        break;
                    }
                }
            }
            blocker.send(&json!({ "event": "updated", "failed": failed }));
        });
    }

    async fn download(&self, name: &str, address: &str) -> Option<String> {
        let file = self.folder.borrow().join("list.part");
        let session = self.environment.session();
        let Answer { status, text, .. } = downloads::fetch(session, address, &file).await?;
        let is_list = (200..300).contains(&status)
            && text.len() <= MAX_LIST_SIZE
            && text.starts_with(['[', '!']);
        if !is_list {
            return None;
        }
        self.send(&json!({ "event": "list", "name": name, "text": text }));
        Some(text)
    }

    /// Reads a text of GitHub. The engine follows the redirections by itself, so the last address is only checked
    /// afterwards: `updates` refuses it when it is told.
    fn fetch(self: &Rc<Self>, Fetch { id, address, .. }: Fetch) {
        let blocker = self.clone();
        glib::spawn_future_local(async move {
            let file = blocker.folder.borrow().join("version.part");
            let session = blocker.environment.session();
            let tell = |news: &str, value: Value| {
                blocker.send(&json!({ "event": "fetched", "id": id, (news): value }));
            };
            match downloads::fetch(session, &address, &file).await {
                None => tell("ended", 0.into()),
                Some(answer) if !is_from_github(&answer.address) => {
                    tell("moved", answer.address.into());
                }
                Some(answer) => {
                    tell("piece", STANDARD.encode(answer.text).into());
                    tell("ended", answer.status.into());
                }
            }
        });
    }
}

/// Names written after `!#include`, which cannot leave the folder of the list.
fn parts(list: &str) -> impl Iterator<Item = &str> {
    list.lines()
        .filter_map(|line| line.strip_prefix("!#include "))
        .map(str::trim)
        .filter(|name| {
            name.ends_with(".txt")
                && name
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-'))
        })
}

/// Every address of the same site, as the engine writes it.
fn site_of(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    Some(format!("{}://{}/*", url.scheme(), url.host_str()?))
}

fn hide(message: &Value) {
    let Some(page) = message["tab"].as_i64().and_then(Page::with_id) else {
        return;
    };
    // The rules of one site must not reach the frames of another one.
    let site = message["frame"]
        .as_u64()
        .and_then(|number| page.site(number as usize));
    let (Some(css), Some(site), Some(contents)) = (message["css"].as_str(), site, page.contents())
    else {
        return;
    };
    contents.add_style_sheet(&webkit::UserStyleSheet::new(
        css,
        webkit::UserContentInjectedFrames::AllFrames,
        webkit::UserStyleLevel::User,
        &[&site],
        &[],
    ));
}

#[cfg(test)]
mod tests {
    use super::parts;

    #[test]
    fn the_parts_of_a_list_stay_in_its_folder() {
        let list = "! title\n!#include filters-2024.txt\n!#include ../../x.txt\n!#include a/b.txt\n\
            !#include https://evil.test/a.txt\n||ads.test^\n";
        assert_eq!(parts(list).collect::<Vec<_>>(), ["filters-2024.txt"]);
    }
}
