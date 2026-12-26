//! What Brume says without being asked: what it did, and what it kept a page from doing. A page cannot draw at this
//! place, and what it is called is always the site that Brume knows.

use serde_json::{Value, json};

use crate::{
    art::{Icon, icons},
    bars::host_of,
    interface::Interface,
    scene::Id,
    state::State,
    texts::Texts,
};

/// Milliseconds during which a short message stays.
const DURATION: u64 = 7000;

/// The other messages tell what did not work.
const GOOD_NEWS: [&str; 6] = [
    "bookmarks-exported",
    "bookmarks-imported",
    "copied",
    "csv-erased",
    "fill-name-only",
    "import-undone",
];

/// A short message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    code: String,
    count: Option<u64>,
    since: u64,
}

impl Toast {
    /// Milliseconds before it goes away.
    pub fn left(&self, now: u64) -> u64 {
        (self.since + DURATION).saturating_sub(now)
    }
}

pub struct Notice {
    pub icon: &'static Icon,
    pub text: String,
    /// What follows the text, and matters less.
    pub more: String,
    pub button: Option<(Id, String)>,
    pub close: Id,
}

pub fn toast(toast: &Toast, texts: Texts) -> Notice {
    let key = format!("toast.{}", toast.code);
    let is_good = GOOD_NEWS.contains(&toast.code.as_str());
    Notice {
        icon: if is_good {
            &icons::CHECK
        } else {
            &icons::WARNING
        },
        text: match toast.count {
            Some(count) => texts.count(&key, count),
            None => texts.get(&key),
        },
        more: String::new(),
        button: None,
        close: Id::CloseToast,
    }
}

/// What Brume kept the page from doing.
pub fn of_page(state: &State, texts: Texts) -> Vec<Notice> {
    let Some(page) = &state.page else {
        return Vec::new();
    };
    let mut notices = Vec::new();
    if let Some((sealed, others)) = page.sealed.split_first() {
        let mut more = texts.count("sealed.count", sealed.count);
        if !others.is_empty() {
            more = format!(
                "{more} {}",
                texts.count("sealed.others", others.len() as u64)
            );
        }
        let text = texts.get(&format!("sealed.{}", sealed.kind));
        notices.push(Notice {
            icon: &icons::LOCK_SIMPLE,
            text: text.replace("{site}", &sealed.host),
            more,
            button: Some((Id::AllowSealed, texts.get("sealed.allow"))),
            close: Id::CloseSealed,
        });
    }
    if let Some(address) = &page.blocked_window {
        // An address without a site is a text that the page chose.
        let mut site = host_of(address);
        let is_site = address.starts_with("http:") || address.starts_with("https:");
        if site.is_empty() {
            site = texts.get("popup.no-site");
        }
        notices.push(Notice {
            icon: &icons::PROHIBIT,
            text: texts.get("popup.blocked").replace("{site}", &site),
            more: String::new(),
            // Brume does not open the others: the engine never lets a page open a file.
            button: is_site.then(|| (Id::OpenBlocked, texts.get("popup.open"))),
            close: Id::CloseBlocked,
        });
    }
    notices
}

impl Interface {
    /// Shows a short message, in place of the former one.
    pub(crate) fn show_toast(&mut self, message: &Value) {
        let code = message["code"].as_str().unwrap_or_default();
        // The button of the toolbar already shows it.
        if !code.is_empty() && code != "download-started" {
            self.view.toast = Some(Toast {
                code: code.to_owned(),
                count: message["count"].as_u64(),
                since: self.view.now,
            });
        }
    }

    pub(crate) fn forget_old_toast(&mut self) {
        let now = self.view.now;
        self.view.toast = self.view.toast.take().filter(|toast| toast.left(now) > 0);
    }

    /// What a button of a notice asks for.
    pub(crate) fn answer_notice(&mut self, id: Id) {
        let page = self.state.page.as_ref();
        let sealed = page.and_then(|page| page.sealed.first());
        // The page can ask for another window just before the click: the answer is about the one that is shown.
        let blocked = page.and_then(|page| page.blocked_window.as_ref());
        let command = match id {
            Id::AllowSealed => match sealed {
                Some(sealed) => {
                    json!({ "cmd": "answer-sealed", "allow": sealed.host, "kind": sealed.kind })
                }
                None => return,
            },
            Id::CloseSealed => json!({ "cmd": "answer-sealed", "allow": null }),
            Id::OpenBlocked => {
                json!({ "cmd": "open-blocked-window", "open": true, "address": blocked })
            }
            Id::CloseBlocked => {
                json!({ "cmd": "open-blocked-window", "open": false, "address": blocked })
            }
            _ => {
                self.view.toast = None;
                return;
            }
        };
        self.send(command);
    }
}
