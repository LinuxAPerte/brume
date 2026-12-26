//! The same rules, written for the content filters of WebKit. Its rules have no number: the order
//! decides, and an exception cancels every rule written before it.

use std::collections::BTreeSet;

use serde_json::{Value, json};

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

/// The rules, and how many have no equivalent.
pub fn to_json(rules: &[Rule]) -> (String, usize) {
    let mut lost = 0;
    let mut written = Vec::new();
    for wanted in [
        priority::BLOCK,
        priority::ALLOW,
        priority::IMPORTANT_BLOCK,
        priority::IMPORTANT_ALLOW,
    ] {
        for rule in rules.iter().filter(|rule| rule.priority == wanted) {
            let found = convert(rule);
            lost += usize::from(found.is_empty());
            written.extend(found);
        }
    }
    // The last ones are the exceptions: a site that works matters more than one more filter.
    let excess = written.len().saturating_sub(MAX_RULES);
    written.drain(..excess);
    (Value::Array(written).to_string(), lost + excess)
}

/// Rules equivalent to `rule`, none if it cannot be expressed.
fn convert(rule: &Rule) -> Vec<Value> {
    let condition = &rule.condition;
    if !condition.excluded_request_methods.is_empty()
        || !condition.excluded_request_domains.is_empty()
    {
        return Vec::new();
    }
    let kind = rule.action["type"].as_str().unwrap_or_default();
    let action = if kind == "block" {
        json!({ "type": "block" })
    } else {
        json!({ "type": "ignore-previous-rules" })
    };
    let Some(patterns) = patterns(condition) else {
        return Vec::new();
    };
    let mut written = Vec::new();
    let mut types = types(condition);
    if kind == "allowAllRequests" && types.contains(&"top-document") {
        types.retain(|name| *name != "top-document");
        let depends_on_page = !condition.initiator_domains.is_empty()
            || !condition.excluded_initiator_domains.is_empty()
            || condition.domain_type.is_some();
        if !depends_on_page {
            written.push(json!({
                "trigger": { "url-filter": ".*", "if-top-url": patterns },
                "action": action,
            }));
        }
    }
    let Some(pages) = pages(condition) else {
        return Vec::new();
    };
    if types.is_empty() {
        return written;
    }
    for pattern in patterns {
        let mut trigger = json!({ "url-filter": pattern, "resource-type": types });
        if condition.is_url_filter_case_sensitive {
            trigger["url-filter-is-case-sensitive"] = true.into();
        }
        if let Some(kind) = condition.domain_type {
            let is_third = kind == "thirdParty";
            trigger["load-type"] = json!([if is_third {
                "third-party"
            } else {
                "first-party"
            }]);
        }
        if let Some((name, hosts)) = &pages {
            trigger[*name] = json!(hosts);
        }
        if condition.request_methods.is_empty() {
            written.push(json!({ "trigger": trigger, "action": action }));
        }
        for method in &condition.request_methods {
            trigger["request-method"] = method.as_str().into();
            written.push(json!({ "trigger": trigger, "action": action }));
        }
    }
    written
}

/// The pages that a rule names: none, those that it needs, or those that it leaves. WebKit takes one
/// list or the other.
#[allow(clippy::type_complexity)]
fn pages(condition: &Condition) -> Option<Option<(&'static str, Vec<String>)>> {
    let with_subdomains =
        |hosts: &BTreeSet<String>| hosts.iter().map(|host| format!("*{host}")).collect();
    let (included, excluded) = (
        &condition.initiator_domains,
        &condition.excluded_initiator_domains,
    );
    match (included.is_empty(), excluded.is_empty()) {
        (true, true) => Some(None),
        (false, true) => Some(Some(("if-domain", with_subdomains(included)))),
        (true, false) => Some(Some(("unless-domain", with_subdomains(excluded)))),
        (false, false) => None,
    }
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
