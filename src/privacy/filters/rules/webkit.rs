//! The same rules, written for the content filters of WebKit. Its rules have no number: the order
//! decides, and an exception cancels every rule written before it.

use std::collections::BTreeSet;

use serde::Serialize;

use super::{Condition, Rule, priority};

/// The engine refuses a longer list as a whole.
const MAX_RULES: usize = 150_000;
/// Start of an address, up to the host.
const HOST_START: &str = "^[^:]+://+([^:/]+\\.)?";
const SEPARATOR: &str = "[^a-zA-Z0-9_.%-]";
/// The names of the types here and there. Some of them share one name in WebKit.
const TYPES: [(&str, &str); 13] = [
    ("main_frame", "top-document"),
    ("sub_frame", "child-document"),
    ("stylesheet", "style-sheet"),
    ("script", "script"),
    ("image", "image"),
    ("image", "svg-document"),
    ("font", "font"),
    ("xmlhttprequest", "fetch"),
    ("ping", "ping"),
    ("csp_report", "csp-report"),
    ("media", "media"),
    ("websocket", "websocket"),
    ("other", "other"),
];

/// A rule as WebKit reads it.
#[derive(Serialize)]
struct Written<'a> {
    action: Action,
    trigger: Trigger<'a>,
}

#[derive(Clone, Copy, Serialize)]
struct Action {
    #[serde(rename = "type")]
    kind: &'static str,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "kebab-case")]
struct Trigger<'a> {
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    if_domain: &'a [String],
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    if_top_url: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    load_type: Option<[&'static str; 1]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    request_method: Option<&'a str>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    resource_type: &'a [&'static str],
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    unless_domain: &'a [String],
    url_filter: &'a str,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    url_filter_is_case_sensitive: bool,
}

/// The text of the rules. Written as they come: all of them at once in memory would take ten times more.
struct List {
    json: Vec<u8>,
    /// Where each rule starts.
    starts: Vec<usize>,
}

impl List {
    fn push(&mut self, action: Action, trigger: Trigger) {
        self.starts.push(self.json.len());
        serde_json::to_writer(&mut self.json, &Written { action, trigger })
            .expect("a rule is made of text");
        self.json.push(b',');
    }

    /// Takes the first rules out.
    fn forget(&mut self, count: usize) {
        let end = self.starts.get(count).copied();
        self.json.drain(1..end.unwrap_or(self.json.len()));
    }

    fn end(mut self) -> String {
        self.json.pop_if(|last| *last == b',');
        self.json.push(b']');
        String::from_utf8(self.json).expect("the rules are text")
    }
}

/// The rules, and how many have no equivalent.
pub fn to_json(rules: &[Rule]) -> (String, usize) {
    let mut lost = 0;
    let mut list = List {
        json: b"[".to_vec(),
        starts: Vec::new(),
    };
    for wanted in [
        priority::BLOCK,
        priority::ALLOW,
        priority::IMPORTANT_BLOCK,
        priority::IMPORTANT_ALLOW,
    ] {
        for rule in rules.iter().filter(|rule| rule.priority == wanted) {
            let before = list.starts.len();
            write(rule, &mut list);
            lost += usize::from(list.starts.len() == before);
        }
    }
    // The last ones are the exceptions: a site that works matters more than one more filter.
    let excess = list.starts.len().saturating_sub(MAX_RULES);
    list.forget(excess);
    (list.end(), lost + excess)
}

/// Adds the rules equivalent to `rule`, none if it cannot be expressed.
fn write(rule: &Rule, list: &mut List) {
    let condition = &rule.condition;
    if !condition.excluded_request_methods.is_empty()
        || !condition.excluded_request_domains.is_empty()
    {
        return;
    }
    let kind = rule.action["type"].as_str().unwrap_or_default();
    let action = Action {
        kind: match kind {
            "block" => "block",
            _ => "ignore-previous-rules",
        },
    };
    let (Some(patterns), Some((pages, other_pages))) = (patterns(condition), pages(condition))
    else {
        return;
    };
    let mut types = types(condition);
    if kind == "allowAllRequests" && types.contains(&"top-document") {
        types.retain(|name| *name != "top-document");
        let depends_on_page =
            !pages.is_empty() || !other_pages.is_empty() || condition.domain_type.is_some();
        if !depends_on_page {
            let trigger = Trigger {
                url_filter: ".*",
                if_top_url: &patterns,
                ..Trigger::default()
            };
            list.push(action, trigger);
        }
    }
    if types.is_empty() {
        return;
    }
    let load_type = condition.domain_type.map(|kind| match kind {
        "thirdParty" => ["third-party"],
        _ => ["first-party"],
    });
    let methods = condition.request_methods.iter().map(|it| Some(it.as_str()));
    let methods: Vec<_> = match condition.request_methods.is_empty() {
        true => vec![None],
        false => methods.collect(),
    };
    for url_filter in &patterns {
        for &request_method in &methods {
            let trigger = Trigger {
                if_domain: &pages,
                load_type,
                request_method,
                resource_type: &types,
                unless_domain: &other_pages,
                url_filter,
                url_filter_is_case_sensitive: condition.is_url_filter_case_sensitive,
                ..Trigger::default()
            };
            list.push(action, trigger);
        }
    }
}

/// The pages that a rule needs, and those that it leaves. WebKit takes one list or the other.
fn pages(condition: &Condition) -> Option<(Vec<String>, Vec<String>)> {
    let with_subdomains =
        |hosts: &BTreeSet<String>| hosts.iter().map(|host| format!("*{host}")).collect();
    let (included, excluded) = (
        &condition.initiator_domains,
        &condition.excluded_initiator_domains,
    );
    (included.is_empty() || excluded.is_empty())
        .then(|| (with_subdomains(included), with_subdomains(excluded)))
}

fn types(condition: &Condition) -> Vec<&'static str> {
    let named = &condition.resource_types;
    let is_kept = |name: &&str| match (named.is_empty(), &condition.excluded_resource_types) {
        (false, _) => named.contains(name),
        (true, excluded) if excluded.is_empty() => *name != "main_frame",
        (true, excluded) => !excluded.contains(name),
    };
    TYPES
        .iter()
        .filter(|(name, _)| is_kept(name))
        .map(|(_, name)| *name)
        .collect()
}

/// The addresses of a rule, as the small set of regular expressions that WebKit accepts.
fn patterns(condition: &Condition) -> Option<Vec<String>> {
    let hosts = &condition.request_domains;
    let text = match (&condition.url_filter, &condition.regex_filter) {
        (Some(url), _) => Some(from_url_filter(url)?),
        (None, Some(regex)) => Some(vec![from_regex(regex)?]),
        (None, None) => None,
    };
    match text {
        Some(text) if hosts.is_empty() => Some(text),
        // Two conditions on the same address cannot be joined.
        Some(_) => None,
        None if hosts.is_empty() => Some(vec![".*".to_owned()]),
        None => {
            let is_covered = |host: &str| {
                host.match_indices('.')
                    .any(|(at, _)| hosts.contains(&host[at + 1..]))
            };
            let kept = hosts.iter().filter(|host| !is_covered(host));
            Some(
                kept.map(|host| format!("{HOST_START}{}[:/]", escape(host)))
                    .collect(),
            )
        }
    }
}

fn from_url_filter(filter: &str) -> Option<Vec<String>> {
    let (mut regex, rest) = if let Some(rest) = filter.strip_prefix("||") {
        (HOST_START.to_owned(), rest)
    } else if let Some(rest) = filter.strip_prefix('|') {
        ("^".to_owned(), rest)
    } else {
        (String::new(), filter.trim_start_matches('*'))
    };
    let (rest, is_end) = match rest.strip_suffix('|') {
        Some(rest) => (rest, true),
        None => (rest.trim_end_matches('*'), false),
    };
    let (rest, has_separator) = match rest.strip_suffix('^') {
        Some(rest) if !is_end => (rest, true),
        _ => (rest, false),
    };
    for character in rest.chars() {
        match character {
            '*' => regex.push_str(".*"),
            '^' => regex.push_str(SEPARATOR),
            character if !character.is_ascii() => return None,
            character => push_escaped(&mut regex, character),
        }
    }
    Some(match (is_end, has_separator) {
        (true, _) => vec![regex + "$"],
        // The end of the address is a separator too.
        (_, true) => vec![format!("{regex}{SEPARATOR}"), regex + "$"],
        _ if regex.is_empty() => vec![".*".to_owned()],
        _ => vec![regex],
    })
}

/// Only what is certain to mean the same: one expression that WebKit cannot read cancels them all.
fn from_regex(regex: &str) -> Option<String> {
    let mut written = String::new();
    let mut characters = regex.chars().peekable();
    let mut is_in_class = false;
    while let Some(character) = characters.next() {
        let is_first = written.is_empty();
        match character {
            '\\' => match characters.next()? {
                'd' if !is_in_class => written.push_str("[0-9]"),
                'w' if !is_in_class => written.push_str("[a-zA-Z0-9_]"),
                next if next.is_ascii_punctuation() => push_escaped(&mut written, next),
                _ => return None,
            },
            '[' if !is_in_class => {
                is_in_class = true;
                written.push('[');
            }
            ']' if is_in_class => {
                is_in_class = false;
                written.push(']');
            }
            '|' | '{' | '}' if !is_in_class => return None,
            '(' if !is_in_class && characters.peek() == Some(&'?') => {
                characters.next();
                if characters.next()? != ':' {
                    return None;
                }
                written.push('(');
            }
            '^' if !is_in_class && !is_first => return None,
            '$' if !is_in_class && characters.peek().is_some() => return None,
            // A lazy repetition finds the same addresses.
            '?' if !is_in_class && written.ends_with(['*', '+', '?']) => {}
            character if !character.is_ascii() || character.is_ascii_control() => return None,
            character => written.push(character),
        }
    }
    (!is_in_class && !written.is_empty()).then_some(written)
}

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len() + 4);
    text.chars().for_each(|c| push_escaped(&mut escaped, c));
    escaped
}

fn push_escaped(regex: &mut String, character: char) {
    if ".+?$()[]{}|\\*^".contains(character) {
        regex.push('\\');
    }
    regex.push(character);
}

#[cfg(test)]
mod tests;
