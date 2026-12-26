//! What the user can know about a file that can harm the computer, and what to do with it. `ui/filecheck.js` and
//! `ui/analysis.js` say the same in the web interface. `bars/file.rs` draws it, under the line of the file in the list.

use serde_json::{Value, json};

use crate::{
    dates,
    downloads::{Action, size},
    state::{Analysis, Download, Inspection, State},
    texts::Texts,
};

const REPORT: &str = "https://www.virustotal.com/gui/file/";

/// What is open about the files, besides what is always there.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Open {
    /// The user asked for what is known of this file, which is already received.
    pub details: Option<u32>,
    /// The sandbox for this file, with an access to the network or not.
    pub sandbox: Option<(u32, bool)>,
    /// The user is asked before this file is sent.
    pub sharing: Option<u32>,
}

/// A line of what is known.
#[derive(Debug, PartialEq, Eq)]
pub struct Fact {
    pub name: String,
    pub text: String,
    pub is_bad: bool,
    pub can_copy: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Button {
    pub action: Action,
    pub name: String,
    /// What a screen reader says.
    pub said: String,
    pub is_enabled: bool,
    pub is_primary: bool,
}

/// The answer of VirusTotal.
#[derive(Debug, PartialEq, Eq)]
pub struct Verdict {
    pub mood: &'static str,
    pub title: String,
    pub others: Vec<String>,
    pub is_bad: bool,
    pub links: Vec<Button>,
}

/// An access that the user can give to the sandbox.
#[derive(Debug, PartialEq, Eq)]
pub struct Network {
    pub name: String,
    pub detail: String,
    pub is_on: bool,
    pub is_enabled: bool,
}

/// What the user can do.
#[derive(Debug, PartialEq, Eq)]
pub enum Lower {
    Choices(Vec<Button>),
    /// A question about one of the choices.
    Question {
        title: String,
        text: String,
        network: Option<Network>,
        buttons: Vec<Button>,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct Sheet {
    pub facts: Vec<Fact>,
    pub verdict: Option<Verdict>,
    pub lower: Lower,
    /// Keep or delete, while the file waits for this answer.
    pub decision: Vec<Button>,
}

impl Sheet {
    /// What Enter uses as soon as a question is asked.
    pub fn first(&self) -> Option<Action> {
        let Lower::Question { buttons, .. } = &self.lower else {
            return None;
        };
        let main = buttons.iter().find(|button| button.is_primary);
        main.or(buttons.first()).map(|button| button.action)
    }

    /// Every part for the keyboard, from top to bottom.
    pub fn stops(&self) -> Vec<Action> {
        let mut stops: Vec<Action> = Vec::new();
        let has_copy = self.facts.iter().any(|fact| fact.can_copy);
        stops.extend(has_copy.then_some(Action::CopyHash));
        let links = self.verdict.iter().flat_map(|verdict| &verdict.links);
        let enabled = |button: &&Button| button.is_enabled;
        stops.extend(links.filter(enabled).map(|button| button.action));
        if let Lower::Question {
            network: Some(network),
            ..
        } = &self.lower
        {
            stops.extend(network.is_enabled.then_some(Action::Network));
        }
        let (Lower::Choices(lower) | Lower::Question { buttons: lower, .. }) = &self.lower;
        let rest = lower.iter().chain(&self.decision);
        stops.extend(rest.filter(enabled).map(|button| button.action));
        stops
    }
}

/// Whether the list shows more than the line of this file.
pub fn is_shown(item: &Download, open: Open) -> bool {
    item.state == "dangerous"
        || item.state == "done" && item.can_harm && open.details == Some(item.id)
}

pub fn sheet(item: &Download, open: Open, state: &State, texts: Texts) -> Sheet {
    let is_asked = open.sharing == Some(item.id);
    let can_send = item.analysis.as_ref().is_some_and(|it| it.can_send);
    let sandbox = open.sandbox.filter(|&(file, _)| file == item.id);
    let lower = match sandbox {
        Some((_, network)) => sandbox_question(network, state, texts),
        None if is_asked && can_send => share_question(item, texts),
        None => return with_choices(item, open, texts),
    };
    Sheet {
        facts: facts(item, texts),
        verdict: verdict(item, is_asked, texts),
        lower,
        decision: Vec::new(),
    }
}

fn with_choices(item: &Download, open: Open, texts: Texts) -> Sheet {
    let name = item.name.as_deref().unwrap_or_default();
    let is_read = |wanted: &str| {
        item.inspection
            .as_ref()
            .is_some_and(|it| it.state == wanted)
    };
    let button = |action: Action, key: &str, is_enabled: bool| {
        let shown = texts.get(key);
        Button {
            action,
            said: format!("{shown} {name}"),
            name: shown,
            is_enabled: is_enabled && !item.is_moving,
            is_primary: action == Action::Delete,
        }
    };
    let is_busy = (item.analysis.as_ref())
        .is_some_and(|it| matches!(it.state.as_str(), "asking" | "sending"));
    let look = button(Action::Look, "analysis.look", is_read("done") && !is_busy);
    let sandbox = button(Action::Sandbox, "sandbox.choose", !is_read("failed"));
    let mut decision = Vec::new();
    if item.state == "dangerous" {
        // The answer is about the file that is described.
        decision.push(button(Action::Keep, "download.keep", !is_read("running")));
        decision.push(button(Action::Delete, "download.delete", true));
    }
    Sheet {
        facts: facts(item, texts),
        verdict: verdict(item, open.sharing == Some(item.id), texts),
        lower: Lower::Choices(vec![look, sandbox]),
        decision,
    }
}

fn facts(item: &Download, texts: Texts) -> Vec<Fact> {
    let fact = |name: &str, text: String| Fact {
        name: texts.get(&format!("file.{name}")),
        text,
        is_bad: false,
        can_copy: false,
    };
    let host = item.host.clone();
    let host = host.unwrap_or_else(|| texts.get("file.origin-unknown"));
    let mut facts = vec![
        fact("size", size(item.received, texts)),
        fact("origin", host),
    ];
    let inspection = item.inspection.as_ref();
    let state = inspection.map_or("running", |inspection| inspection.state.as_str());
    match (state, inspection) {
        ("done", Some(inspection)) => {
            facts.push(Fact {
                is_bad: inspection.signature.state == "broken",
                ..fact("signature", signature(inspection, texts))
            });
            facts.push(Fact {
                can_copy: true,
                ..fact("sha256", inspection.sha256.clone())
            });
        }
        ("failed", _) => facts.push(fact("signature", texts.get("file.unreadable"))),
        _ => {
            facts.push(fact("signature", texts.get("file.reading")));
            facts.push(fact("sha256", texts.get("file.reading")));
        }
    }
    facts
}

fn signature(inspection: &Inspection, texts: Texts) -> String {
    let signer = inspection.signature.signer.clone();
    let signer = signer.unwrap_or_else(|| texts.get("file.signer-unknown"));
    texts
        .get(&format!("file.signature-{}", inspection.signature.state))
        .replace("{name}", &signer)
}

fn verdict(item: &Download, is_sharing: bool, texts: Texts) -> Option<Verdict> {
    let analysis = item.analysis.as_ref()?;
    let state = analysis.state.as_str();
    let mood = match state {
        "report" if analysis.flagged > 0 => "danger",
        "report" => "nothing",
        "asking" => "searching",
        "sending" => "loading",
        "failed" => "error",
        _ => "waiting",
    };
    let mut words = words(analysis, texts).into_iter();
    let link = |action: Action, key: &str, is_enabled: bool| Button {
        action,
        name: texts.get(key),
        said: texts.get(key),
        is_enabled,
        is_primary: false,
    };
    let mut links = Vec::new();
    if matches!(state, "report" | "unfinished") {
        links.push(link(Action::Report, "analysis.report", true));
    }
    if analysis.can_send {
        links.push(link(Action::AskToShare, "analysis.send", !is_sharing));
    }
    Some(Verdict {
        mood,
        title: words.next().unwrap_or_default(),
        others: words.collect(),
        is_bad: analysis.flagged > 0,
        links,
    })
}

fn words(analysis: &Analysis, texts: Texts) -> Vec<String> {
    let flagged = analysis.flagged;
    match analysis.state.as_str() {
        "failed" => vec![texts.get(&format!("analysis.failed-{}", analysis.reason))],
        "unknown" => {
            let mut words = vec![texts.get("analysis.unknown")];
            words.extend((!analysis.can_send).then(|| texts.get("analysis.too-big")));
            words
        }
        "report" => {
            let first = if flagged > 0 {
                texts.count("analysis.flagged", flagged)
            } else {
                texts.get("analysis.nothing")
            };
            let mut words = vec![texts.with_number(&first, "{engines}", analysis.engines)];
            words.extend(match flagged {
                0 => Some(texts.get("analysis.nothing-detail")),
                1 => Some(texts.get("analysis.one-detail")),
                _ => None,
            });
            words.extend(analysis.local_date.filter(|&date| date != 0).map(|date| {
                let date = dates::said(date, texts.is_french);
                texts.get("analysis.date").replace("{date}", &date)
            }));
            words
        }
        state => vec![texts.get(&format!("analysis.{state}"))],
    }
}

fn answer(action: Action, key: &str, is_primary: bool, texts: Texts) -> Button {
    Button {
        action,
        name: texts.get(key),
        said: texts.get(key),
        is_enabled: true,
        is_primary,
    }
}

fn sandbox_question(network: bool, state: &State, texts: Texts) -> Lower {
    let question = |text: &str, network, buttons| Lower::Question {
        title: String::new(),
        text: texts.get(text),
        network,
        buttons,
    };
    if state.sandbox != "ready" {
        let reason = if state.sandbox == "busy" {
            "sandbox.busy"
        } else {
            "sandbox.missing"
        };
        let back = answer(Action::LeaveSandbox, "sandbox.back", false, texts);
        return question(reason, None, vec![back]);
    }
    let is_mullvad = state.settings.mullvad;
    let detail = if is_mullvad {
        "sandbox.network-mullvad"
    } else if network {
        "sandbox.network-on"
    } else {
        "sandbox.network-off"
    };
    let network = Network {
        name: texts.get("sandbox.network"),
        detail: texts.get(detail),
        is_on: network && !is_mullvad,
        is_enabled: !is_mullvad,
    };
    let buttons = vec![
        answer(Action::LeaveSandbox, "sandbox.cancel", false, texts),
        answer(Action::OpenSandbox, "sandbox.open", true, texts),
    ];
    question("sandbox.text", Some(network), buttons)
}

/// Asked each time: a file that was sent cannot be taken back.
fn share_question(item: &Download, texts: Texts) -> Lower {
    let name = item.name.as_deref().unwrap_or_default();
    Lower::Question {
        title: texts.get("analysis.share-title").replace("{name}", name),
        text: texts.get("analysis.share-text"),
        network: None,
        buttons: vec![
            answer(Action::LeaveSharing, "cancel", false, texts),
            answer(Action::Share, "analysis.share", false, texts),
        ],
    }
}

/// What Brume is asked to do by a button that is not only for the list itself.
pub fn command(action: Action, item: &Download, open: Open, state: &State) -> Option<Value> {
    let id = item.id;
    let download = |action: &str| json!({ "cmd": "download", "id": id, "action": action });
    let ask = |action: &str| json!({ "cmd": "analysis", "action": action, "id": id });
    Some(match action {
        Action::Keep => download("keep"),
        Action::Delete => download("delete"),
        Action::CopyHash => ask("copy-hash"),
        Action::Look if state.analysis.is_on => ask("look"),
        // The user has to say yes to VirusTotal first.
        Action::Look => {
            json!({ "cmd": "open", "panel": "section", "data": { "section": "analysis" } })
        }
        Action::Report => {
            let hash = &item.inspection.as_ref()?.sha256;
            json!({ "cmd": "navigate", "input": format!("{REPORT}{hash}"), "newTab": true, "background": false })
        }
        Action::Share => ask("send"),
        Action::OpenSandbox => {
            let network = open.sandbox.is_some_and(|(_, network)| network);
            json!({ "cmd": "open-in-sandbox", "id": id, "network": network && !state.settings.mullvad })
        }
        _ => return None,
    })
}
