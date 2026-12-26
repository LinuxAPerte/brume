//! Turns network filters into `declarativeNetRequest` rules.
//!
//! The engine rejects the whole file if it contains one invalid rule, for example with an empty
//! list or a wrong pattern. The parser only lets valid hosts and patterns through, and the
//! conditions built here never contain an empty list.

#[cfg(any(target_os = "linux", test))]
pub mod webkit;

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Value, json};

use super::domains::Selection;
use super::parse::{Filter, Modifier, Pattern};
use super::types::Types;

/// The highest number wins. The exceptions to `removeparam` stay below the blocking rules, because
/// they do not allow a blocked request. The other rules of the browser start at 10.
mod priority {
    pub const REMOVE_PARAM: u8 = 1;
    pub const KEEP_PARAM: u8 = 2;
    pub const BLOCK: u8 = 3;
    pub const ALLOW: u8 = 4;
    pub const IMPORTANT_BLOCK: u8 = 5;
    pub const IMPORTANT_ALLOW: u8 = 6;
}

/// Limit of the engine for one rule file.
const MAX_REGEX_RULES: usize = 1000;

pub struct Built {
    /// Numbered from 1, the blocking rules first.
    pub rules: Vec<Rule>,
    pub blocking_rules: usize,
    pub blocked_hosts: usize,
    pub skipped: usize,
}

#[derive(Serialize)]
pub struct Rule {
    id: usize,
    priority: u8,
    action: Value,
    condition: Condition,
}

#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
struct Condition {
    #[serde(skip_serializing_if = "Option::is_none")]
    url_filter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    regex_filter: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    is_url_filter_case_sensitive: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    domain_type: Option<&'static str>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    initiator_domains: BTreeSet<String>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    excluded_initiator_domains: BTreeSet<String>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    request_domains: BTreeSet<String>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    excluded_request_domains: BTreeSet<String>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    request_methods: BTreeSet<String>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    excluded_request_methods: BTreeSet<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    resource_types: Vec<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    excluded_resource_types: Vec<&'static str>,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Action {
    Block,
    Allow,
    /// Allows a page or a frame, and everything it loads.
    AllowAllRequests,
    RemoveParam(String),
}

/// A rule before merging.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Draft {
    priority: u8,
    action: Action,
    condition: Condition,
}

/// Resource types covered by a rule.
#[derive(Clone, Copy)]
enum Scope {
    Only(Types),
    /// Everything except pages and these types.
    AllBut(Types),
}

/// Converts the filters and merges the rules that only differ by the blocked host.
pub fn build(filters: &[Filter]) -> Built {
    let mut skipped = 0;
    let mut drafts = BTreeSet::new();
    let mut by_host: BTreeMap<Draft, BTreeSet<&str>> = BTreeMap::new();
    for filter in filters {
        let found = convert(filter);
        skipped += usize::from(found.is_empty());
        for draft in found {
            match &filter.pattern {
                Pattern::Host(host) if draft.condition.url_filter.is_none() => {
                    by_host.entry(draft).or_default().insert(host);
                }
                _ => {
                    drafts.insert(draft);
                }
            }
        }
    }
    let blocked_hosts: BTreeSet<&str> = by_host
        .iter()
        .filter(|(draft, _)| {
            draft.action == Action::Block && draft.condition == Condition::default()
        })
        .flat_map(|(_, hosts)| hosts.iter().copied())
        .collect();
    let blocked_hosts = blocked_hosts.len();
    for (mut draft, hosts) in by_host {
        draft.condition.request_domains = hosts.into_iter().map(str::to_owned).collect();
        drafts.insert(draft);
    }

    let mut blocking = Vec::new();
    let mut others = Vec::new();
    let mut params: BTreeMap<Condition, BTreeSet<String>> = BTreeMap::new();
    let mut regex_rules = 0;
    for draft in drafts {
        if draft.condition.regex_filter.is_some() {
            regex_rules += 1;
            if regex_rules > MAX_REGEX_RULES {
                skipped += 1;
                continue;
            }
        }
        let (rules, kind) = match draft.action {
            Action::Block => (&mut blocking, "block"),
            Action::Allow => (&mut others, "allow"),
            Action::AllowAllRequests => (&mut others, "allowAllRequests"),
            Action::RemoveParam(name) => {
                params.entry(draft.condition).or_default().insert(name);
                continue;
            }
        };
        rules.push(Rule::new(
            draft.priority,
            json!({ "type": kind }),
            draft.condition,
        ));
    }
    for (condition, names) in &params {
        add_param_rules(&mut others, condition, names);
    }
    let blocking_rules = blocking.len();
    let mut rules = blocking;
    rules.append(&mut others);
    for (index, rule) in rules.iter_mut().enumerate() {
        rule.id = index + 1;
    }
    Built {
        rules,
        blocking_rules,
        blocked_hosts,
        skipped,
    }
}

#[cfg(any(windows, test))]
pub fn to_json(rules: &[Rule]) -> String {
    serde_json::to_string(rules).unwrap_or_else(|_| "[]".to_owned())
}

impl Rule {
    /// The rules are numbered once they are all known.
    fn new(priority: u8, action: Value, condition: Condition) -> Rule {
        Rule {
            id: 0,
            priority,
            action,
            condition,
        }
    }
}

/// A matching rule that changes nothing hides the other `removeparam` rules, so each rule must only
/// match when its parameter is present. It then removes all the parameters of the group, which
/// avoids one redirection per parameter.
fn add_param_rules(rules: &mut Vec<Rule>, condition: &Condition, names: &BTreeSet<String>) {
    let action = json!({
        "type": "redirect",
        "redirect": { "transform": { "queryTransform": { "removeParams": names } } }
    });
    for name in names {
        let url_filters = match &condition.url_filter {
            None => vec![format!("^{name}=")],
            // The separator that ends the pattern can be the one before the parameter.
            Some(url) if url.ends_with(['^', '?', '&']) => {
                vec![format!("{url}*^{name}="), format!("{url}{name}=")]
            }
            Some(url) => vec![format!("{url}*^{name}=")],
        };
        for url_filter in url_filters {
            let condition = Condition {
                url_filter: Some(url_filter),
                is_url_filter_case_sensitive: true,
                ..condition.clone()
            };
            rules.push(Rule::new(priority::REMOVE_PARAM, action.clone(), condition));
        }
    }
}

/// Rules equivalent to a filter, none if it cannot be expressed.
fn convert(filter: &Filter) -> Vec<Draft> {
    let (priority, action) = match (&filter.modifier, filter.exception, filter.important) {
        (Modifier::RemoveParam(name), false, _) if accepts_suffix(&filter.pattern) => {
            (priority::REMOVE_PARAM, Action::RemoveParam(name.clone()))
        }
        (Modifier::RemoveParam(_), false, _) => return Vec::new(),
        (Modifier::RemoveParam(_), true, _) => (priority::KEEP_PARAM, Action::Allow),
        _ if matches_everything(filter) => return Vec::new(),
        (_, true, false) => (priority::ALLOW, Action::Allow),
        (_, true, true) => (priority::IMPORTANT_ALLOW, Action::Allow),
        (_, false, false) => (priority::BLOCK, Action::Block),
        (_, false, true) => (priority::IMPORTANT_BLOCK, Action::Block),
    };
    let mut drafts = Vec::new();
    let mut add = |filter: &Filter, action: &Action, scope: Scope| {
        if !matches!(scope, Scope::Only(Types::NONE)) {
            drafts.push(Draft {
                priority,
                action: action.clone(),
                condition: Condition::new(filter, scope),
            });
        }
    };
    let types = match Scope::of(filter) {
        None => return Vec::new(),
        Some(Scope::Only(types)) if types.contains(Types::MAIN_FRAME) => types,
        Some(scope) => {
            add(filter, &action, scope);
            return drafts;
        }
    };

    let frames = Types::MAIN_FRAME.with(Types::SUB_FRAME);
    let groups = if priority == priority::ALLOW || priority == priority::IMPORTANT_ALLOW {
        vec![
            (Action::AllowAllRequests, frames),
            (action, types.without(frames)),
        ]
    } else {
        vec![(action, types)]
    };
    let depends_on_page = !filter.from.is_empty() || filter.third_party.is_some();
    for (action, types) in groups {
        if types.contains(Types::MAIN_FRAME) && depends_on_page {
            if let Some(page) = page_filter(filter) {
                add(&page, &action, Scope::Only(Types::MAIN_FRAME));
            }
            add(
                filter,
                &action,
                Scope::Only(types.without(Types::MAIN_FRAME)),
            );
        } else {
            add(filter, &action, Scope::Only(types));
        }
    }
    drafts
}

/// For a page, the lists mean the page itself by `domain=` and consider it as its own first party.
/// The engine means the page that contained the link. `None` if the filter excludes all pages or
/// cannot be expressed.
fn page_filter(filter: &Filter) -> Option<Filter> {
    if filter.third_party == Some(true) {
        return None;
    }
    let mut page = filter.clone();
    page.third_party = None;
    let from = std::mem::take(&mut page.from);
    if !from.included.is_empty() {
        if !page.to.included.is_empty() {
            return None;
        }
        page.to.included = from.included;
    }
    page.to.excluded.extend(from.excluded);
    Some(page)
}

/// Protects against a line that would block or allow the whole web. Without a host, a filter such as
/// `*$ping,third-party` must name its types, and not pages.
fn matches_everything(filter: &Filter) -> bool {
    let any_url = match &filter.pattern {
        Pattern::Anything => true,
        Pattern::Host(_) | Pattern::Regex(_) => false,
        Pattern::Url(url) => {
            let letters: String = url.chars().filter(char::is_ascii_alphanumeric).collect();
            matches!(letters.as_str(), "" | "http" | "https")
        }
    };
    let any_host = filter.from.included.is_empty() && filter.to.included.is_empty();
    let any_type = filter.types.is_empty() || filter.types.contains(Types::MAIN_FRAME);
    any_url && any_host && any_type
}

/// Tells whether the name of a parameter can be added at the end of the pattern.
fn accepts_suffix(pattern: &Pattern) -> bool {
    match pattern {
        Pattern::Anything | Pattern::Host(_) => true,
        Pattern::Url(url) => !url.ends_with('|'),
        Pattern::Regex(_) => false,
    }
}

impl Scope {
    /// `None` if nothing is left.
    fn of(filter: &Filter) -> Option<Scope> {
        let excluded = filter.excluded_types.without(Types::UNTRANSLATABLE);
        let named = match filter.modifier {
            Modifier::RemoveParam(_) if filter.types.is_empty() => {
                Types::MAIN_FRAME.with(Types::SUB_FRAME).with(Types::XHR)
            }
            _ => filter.types,
        };
        if named.is_empty() {
            let nothing_left = excluded.with(Types::MAIN_FRAME) == Types::ALL;
            return (!nothing_left).then_some(Scope::AllBut(excluded));
        }
        let types = named.without(excluded).without(Types::UNTRANSLATABLE);
        (!types.is_empty()).then_some(Scope::Only(types))
    }
}

impl Condition {
    fn new(filter: &Filter, scope: Scope) -> Condition {
        let mut condition = Condition {
            domain_type: filter.third_party.map(|third_party| {
                if third_party {
                    "thirdParty"
                } else {
                    "firstParty"
                }
            }),
            initiator_domains: filter.from.included.clone(),
            excluded_initiator_domains: filter.from.excluded.clone(),
            request_domains: filter.to.included.clone(),
            excluded_request_domains: filter.to.excluded.clone(),
            ..Condition::default()
        };
        match &filter.pattern {
            Pattern::Anything => {}
            Pattern::Host(host) if !filter.to.included.is_empty() => {
                condition.url_filter = Some(format!("||{host}^"));
            }
            // Goes to `request_domains` when the rules are merged.
            Pattern::Host(_) => {}
            Pattern::Url(url) => condition.url_filter = Some(url.clone()),
            Pattern::Regex(regex) => condition.regex_filter = Some(regex.clone()),
        }
        let has_text = condition.url_filter.is_some() || condition.regex_filter.is_some();
        condition.is_url_filter_case_sensitive = filter.match_case && has_text;
        // The engine takes one list or the other.
        let Selection { included, excluded } = &filter.methods;
        if included.is_empty() {
            condition.excluded_request_methods = excluded.clone();
        } else {
            condition.request_methods = included.clone();
        }
        match scope {
            Scope::Only(types) => condition.resource_types = types.names(),
            Scope::AllBut(types) if types.is_empty() => {}
            // Without a list the engine leaves the pages out, but a list replaces this default.
            Scope::AllBut(types) => {
                condition.excluded_resource_types = types.with(Types::MAIN_FRAME).names();
            }
        }
        condition
    }
}
