//! What the interface knows. After each batch of events, the parts that changed are sent to it.

mod tabs;

use std::{borrow::Cow, collections::HashMap};

use brume_native::{Interface, straight};
use serde_json::{Value, json};

use super::{App, bubble::Bubble, preferences::Change, shades, tab::Tab};
use crate::{engine::requests::MenuTarget, privacy::site::site_of, storage::settings::Style};

/// Longest text of a page that the interface receives, in bytes. A page can give itself an address
/// of two million characters, and the interface would freeze to draw it.
const MAX_TEXT: usize = 10_000;

pub(super) fn cut(text: &str) -> Cow<'_, str> {
    if text.len() <= MAX_TEXT {
        return text.into();
    }
    format!("{}…", &text[..text.floor_char_boundary(MAX_TEXT)]).into()
}

/// Address without the name and the password that it can hold: they can look like another site, and
/// push the real one out of sight.
pub(super) fn without_credentials(address: &str) -> Cow<'_, str> {
    let Some((scheme, rest)) = address.split_once("://") else {
        return address.into();
    };
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    match rest[..host_end].rfind('@') {
        Some(end) => format!("{scheme}://{}", &rest[end + 1..]).into(),
        None => address.into(),
    }
}

/// The parts that are small enough to be built each time.
pub type Parts = [(&'static str, Value); 12];

/// Those that can be long, and are only built when they changed.
const LONG: [&str; 3] = ["bookmarks", "vault", "import"];

/// Name, revision and content of a part.
type LongPart = (&'static str, u64, fn(&App) -> Value);

#[derive(Default)]
pub struct Outbox {
    /// Last version sent of each part.
    sent: HashMap<&'static str, Value>,
    /// Last revision sent of the parts that can be long: they are only built when they changed.
    revisions: HashMap<&'static str, u64>,
    /// The interface has loaded and listens.
    pub ready: bool,
    /// It has drawn something too, and can have the keyboard.
    pub drawn: bool,
    /// Current match and number of matches of the search in the page.
    pub found: Option<(u32, u32)>,
}

impl Outbox {
    pub fn reset(&mut self) {
        self.sent.clear();
        self.revisions.clear();
        self.ready = false;
        self.drawn = false;
    }
}

impl App {
    pub(super) fn publish(&mut self) {
        self.follow_veil();
        self.update_title();
        self.follow_needs();
        let is_heard = self.outbox.ready && self.interface.is_some();
        if !is_heard && self.native.is_none() {
            return;
        }
        let parts = self.parts();
        self.publish_to_bars(&parts);
        let Some(interface) = self.interface.as_ref().filter(|_| is_heard) else {
            return;
        };
        let mut outbox = std::mem::take(&mut self.outbox);
        // Two menus would take the keyboard from each other: the bars draw the one of a page.
        let is_drawn = self.native.is_some() && self.menu.as_ref().is_some_and(|menu| menu.in_page);
        self.deliver(&mut outbox, &parts, &LONG, &|part, value| {
            let value = if part == "menu" && is_drawn {
                &Value::Null
            } else {
                value
            };
            let message = json!({ "type": "state", "part": part, "value": value });
            interface.post(&message.to_string());
        });
        self.outbox = outbox;
    }

    fn parts(&self) -> Parts {
        [
            ("window", self.window_state()),
            ("tabs", self.tabs_state()),
            ("page", self.page_state()),
            ("settings", self.settings_state()),
            ("downloads", self.downloads_state()),
            ("sandbox", json!(self.sandbox_state())),
            ("analysis", self.analysis_state()),
            ("question", self.question_state()),
            ("menu", self.menu_state()),
            ("blocker", self.blocker.state()),
            ("proxy", json!(self.proxy)),
            ("update", self.update_state()),
        ]
    }

    /// Everything at once, for the tests.
    pub(super) fn whole_state(&self) -> Value {
        let state = std::cell::RefCell::new(json!({}));
        self.deliver(
            &mut Outbox::default(),
            &self.parts(),
            &LONG,
            &|part, value| {
                state.borrow_mut()[part] = value.clone();
            },
        );
        state.into_inner()
    }

    /// Gives what changed since the last time. `long` names the long parts that are wanted.
    pub(super) fn deliver(
        &self,
        outbox: &mut Outbox,
        parts: &Parts,
        long: &[&str],
        post: &dyn Fn(&str, &Value),
    ) {
        let long_parts: [LongPart; 3] = [
            (
                "bookmarks",
                self.bookmarks.revision() + self.icons.revision(),
                Self::bookmarks_state,
            ),
            ("vault", self.vault_revision, Self::vault_state),
            ("import", self.importing.revision(), Self::import_state),
        ];
        for (part, revision, state) in long_parts {
            if !long.contains(&part) {
                continue;
            }
            if outbox.revisions.insert(part, revision) != Some(revision) {
                post(part, &state(self));
            }
        }
        for (part, value) in parts {
            if outbox.sent.get(part) != Some(value) {
                post(part, value);
                outbox.sent.insert(part, value.clone());
            }
        }
    }

    fn update_title(&self) {
        // The names of the windows are in the taskbar, that a shared screen shows.
        let shown = self.tabs.active().filter(|_| !self.veil.is_drawn());
        let title = shown.map(Tab::shown_title).unwrap_or_default();
        let title = if title.is_empty() {
            "Brume".to_owned()
        } else {
            format!("{title} — Brume")
        };
        self.window.set_title(&title);
    }

    /// Sends a one-time message.
    pub(super) fn send(&self, message: &Value) {
        if self.outbox.ready
            && let Some(interface) = &self.interface
        {
            interface.post(&message.to_string());
        } else if let Some(native) = &self.native {
            native.helper.keep(message);
            native.bars.answered(message);
        }
    }

    /// Shows a short message. The interface owns the texts.
    pub(super) fn toast(&self, code: &str) {
        self.send(&json!({ "type": "toast", "code": code }));
    }

    pub(super) fn toast_count(&self, code: &str, count: usize) {
        self.send(&json!({ "type": "toast", "code": code, "count": count }));
    }

    /// Opens a panel of the interface and gives it the keyboard.
    pub(super) fn open_panel(&mut self, panel: &str) {
        self.open_panel_about(panel, &Value::Null);
    }

    pub(super) fn open_panel_about(&mut self, panel: &str, data: &Value) {
        // The panel, or the field to fill, may depend on what has just changed.
        self.publish();
        let is_in_bars = match panel {
            "find" => self.find_in_bars(),
            "downloads" => self.downloads_in_bars(),
            "file-check" => self.toggle_in_bars(Interface::offer_list),
            "bookmark" => self.bookmark_in_bars(data),
            "site" => self.toggle_in_bars(Interface::toggle_site),
            "logins" => self.toggle_in_bars(Interface::toggle_accounts),
            "mullvad" => self.toggle_in_bars(Interface::toggle_mullvad),
            "palette" => self.toggle_in_bars(Interface::toggle_palette),
            // Nothing else shows an address there.
            "address" if self.is_fullscreen() => self.toggle_in_bars(Interface::open_palette),
            _ => false,
        };
        if is_in_bars {
            return;
        }
        let message = self.layout.ask(panel, data);
        self.send(&message);
        if self.native.is_some() && !self.outbox.ready {
            if !self.must_wait_for_bars() {
                self.focus_view();
            }
        } else if self.native.is_none() && !self.outbox.drawn {
            self.wait_for_interface(message);
        } else if let Some(interface) = &self.interface {
            // The interface confirms it later. A tab that goes away before would give the keyboard to another page.
            self.layout.is_typing |= panel != "file-check";
            interface.focus();
        }
    }

    /// Whether what is around the site is drawn by the page of the interface, and not by the bars of the program.
    pub(super) fn draws_as_a_page(&self) -> bool {
        self.native.is_none() || self.outbox.ready
    }

    pub(super) fn focus_address(&mut self) {
        let has_field = !self.is_fullscreen()
            && self
                .tabs
                .active()
                .is_some_and(|tab| tab.kind != super::tab::Kind::Settings);
        // The page of the interface has its own field, and covers this one.
        if has_field && self.native.is_some() && !self.outbox.ready {
            self.publish();
            if let Some(native) = &self.native {
                native.bars.change(brume_native::Interface::start_typing);
            }
            self.layout.is_typing = true;
            return;
        }
        // The interface confirms it later: a page that arrives before would take the keyboard, and what is typed.
        self.layout.is_typing |= self.draws_as_a_page();
        self.open_panel("address");
    }

    fn window_state(&self) -> Value {
        json!({
            "maximized": self.window.is_maximized(),
            "fullscreen": self.is_fullscreen(),
            "notice": self.layout.notices.state(),
            "focused": self.layout.focused,
            "veil": self.veil_reason(),
        })
    }

    fn page_state(&self) -> Value {
        let Some(tab) = self.tabs.active() else {
            return Value::Null;
        };
        let shown_url = tab.shown_url();
        let site = url::Url::parse(shown_url)
            .ok()
            .and_then(|url| site_of(&url));
        let origin = super::questions::origin_of(shown_url);
        let has = |sites: &std::collections::BTreeSet<String>| {
            site.as_ref().is_some_and(|site| sites.contains(site))
        };
        json!({
            "tab": tab.id,
            "kind": tab.kind,
            "url": cut(&without_credentials(shown_url)),
            "title": cut(tab.shown_title()),
            "site": site,
            "origin": origin,
            "connection": Self::connection(tab),
            "loading": tab.loading,
            "painted": tab.has_content() && tab.picture().is_none(),
            "picture": tab.picture(),
            "problem": tab.problem,
            "canGoBack": tab.can_go_back || self.before_settings(tab).is_some(),
            "canGoForward": tab.can_go_forward,
            "zoom": (tab.zoom * 100.0).round(),
            "blocked": tab.blocked_total,
            "blockedHosts": tab.blocked,
            "blockerOff": has(&self.settings.unblocked_sites),
            "kept": !self.settings.forget_sites || has(&self.settings.kept_sites),
            "veiled": has(&self.settings.veiled_sites),
            "turbo": has(&self.settings.turbo_sites),
            "httpAllowed": has(&self.settings.http_sites),
            "permissions": origin.map(|origin| self.permissions_of(&origin)),
            "bookmark": self.bookmarks.find(shown_url).map(|bookmark| bookmark.id),
            "blockedWindow": tab.blocked_window,
            "sealed": tab.sealing.stopped,
            "bubble": tab.bubble.as_ref().map(Bubble::state),
            "found": self.outbox.found,
        })
    }

    fn settings_state(&self) -> Value {
        let mut settings = json!(self.settings);
        settings["version"] = json!(env!("CARGO_PKG_VERSION"));
        settings["backdrop"] = json!(self.icons.backdrop_version());
        let accent = &self.settings.accent;
        settings["shades"] = match self.settings.style {
            Style::Simple => json!(shades::shades(accent)),
            Style::Cells => json!(shades::cells::shades(accent)),
        };
        settings["system"] = json!(std::env::consts::OS);
        settings["engineVersion"] = json!(self.engine.version());
        settings["downloadFolder"] = json!(
            self.settings
                .download_folder
                .clone()
                .or_else(crate::platform::shell::downloads_folder)
        );
        // Not a choice shown in the interface.
        settings["window"] = Value::Null;
        settings
    }

    fn bookmarks_state(&self) -> Value {
        let items: Vec<_> = self
            .bookmarks
            .items()
            .iter()
            .map(|bookmark| {
                let mut item = json!(bookmark);
                item["icon"] = json!(self.icons.kept_name(&bookmark.url));
                item
            })
            .collect();
        json!(items)
    }

    fn downloads_state(&self) -> Value {
        let items: Vec<_> = self
            .downloads
            .items
            .iter()
            .rev()
            .map(|item| {
                json!({
                    "id": item.id,
                    "name": item.path.file_name().map(|name| name.to_string_lossy()),
                    "host": url::Url::parse(&item.url)
                        .ok()
                        .and_then(|url| url.host_str().map(str::to_owned)),
                    "state": item.state(),
                    "canHarm": item.can_harm(),
                    "inspection": item.inspection,
                    "isMoving": item.waiting.as_ref().is_some_and(|waiting| waiting.is_moving),
                    "analysis": item.analysis,
                    "received": item.download.received(),
                    "total": item.download.total(),
                    "isEndKnown": item.download.is_end_known(),
                    "canResume": item.download.can_resume(),
                    // The other addresses only exist in their page.
                    "canRetry": item.url.starts_with("http") && !item.is_from_bubble,
                })
            })
            .collect();
        json!(items)
    }

    pub(super) fn question_state(&self) -> Value {
        if self.questions.leaving {
            return json!({ "kind": "leaving", "count": self.downloads.running() });
        }
        if let Some(change) = &self.questions.change {
            return json!({
                "kind": "restarting",
                "count": self.downloads.running(),
                "mullvadStaysOff": matches!(change, Change::Mullvad(true)),
            });
        }
        if let Some(tab) = self.tabs.active()
            && let Some(dialog) = &tab.dialog
        {
            return json!({
                "kind": "dialog",
                "id": tab.dialog_count,
                "dialog": dialog.kind,
                "origin": super::questions::origin_of(&dialog.address),
                "message": cut(&dialog.message),
                "text": cut(&dialog.default_text),
                "canSilence": tab.dialog_count > 1,
            });
        }
        if let Some(outside) = self.tabs.active().and_then(|tab| tab.outside.as_ref()) {
            return json!({
                "kind": "outside",
                "id": outside.id,
                "origin": outside.origin,
                "application": outside.application,
                "address": super::outside::without_password(&outside.address),
                "withoutProxy": self.settings.mullvad,
            });
        }
        let active = self.tabs.active_id();
        if let Some(question) = active.and_then(|tab| self.sign_in_state(tab)) {
            return question;
        }
        let question = active.and_then(|tab| self.questions.for_tab(tab));
        question.map_or(Value::Null, |question| {
            json!({
                "kind": "permission",
                "id": question.id,
                "origin": question.origin,
                "permission": question.request.permission,
            })
        })
    }

    fn menu_state(&self) -> Value {
        self.menu.as_ref().map_or(Value::Null, |menu| {
            let selection = menu.target.selection.as_deref();
            let target = MenuTarget {
                selection: selection.map(|text| straight(&cut(text))),
                ..menu.target.clone()
            };
            json!({
                "target": target,
                "cleanLink": menu.clean_link,
                "opensLink": menu.link.is_some(),
                "opensImage": menu.image.is_some(),
                "items": menu.items,
                "inPage": menu.in_page,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_real_site_is_always_shown() {
        for (address, shown) in [
            ("https://a.test/x@y", "https://a.test/x@y"),
            ("https://ada:secret@a.test/x", "https://a.test/x"),
            ("https://www.bank.test%2Flogin@a.test/", "https://a.test/"),
            ("https://bank.test@b@a.test?c@d", "https://a.test?c@d"),
            ("about:blank", "about:blank"),
            ("data:text/html,a@b", "data:text/html,a@b"),
        ] {
            assert_eq!(without_credentials(address), shown);
        }
    }

    #[test]
    fn long_texts_are_cut_between_characters() {
        assert_eq!(cut("été"), "été");
        assert_eq!(cut(&"a".repeat(MAX_TEXT)), "a".repeat(MAX_TEXT));
        let long = format!("a{}", "é".repeat(MAX_TEXT));
        let expected = format!("a{}…", "é".repeat(MAX_TEXT / 2 - 1));
        assert_eq!(cut(&long), expected);
    }
}
