//! Reads one line of a filter list.

use std::net::IpAddr;

use super::domains::{self, Selection};
use super::options;
use super::regex;
use super::types::Types;

/// Hosts files also name the machine itself, usually without a dot.
const LOCAL_NAME: &str = "localhost.localdomain";

const METHODS: [&str; 8] = [
    "connect", "delete", "get", "head", "options", "patch", "post", "put",
];

pub enum Line {
    Network(Vec<Filter>),
    /// Cancels the filter written the same way (`$badfilter`).
    Disable(Filter),
    /// A network filter that no rule can express.
    Unsupported,
    /// Not a network filter.
    Other,
}

/// A network filter. Two filters written differently but meaning the same are equal.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Filter {
    pub exception: bool,
    pub important: bool,
    pub match_case: bool,
    pub pattern: Pattern,
    /// Types named by the options. Without any, the filter applies to all of them.
    pub types: Types,
    /// Types refused by the options.
    pub excluded_types: Types,
    pub third_party: Option<bool>,
    /// Pages making the request.
    pub from: Selection,
    /// Hosts receiving the request.
    pub to: Selection,
    pub methods: Selection,
    pub modifier: Modifier,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Pattern {
    Anything,
    /// `||host^`
    Host(String),
    /// Text valid as `urlFilter`: ASCII, not empty, without a leading `||*`.
    Url(String),
    /// Text valid as `regexFilter`.
    Regex(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Modifier {
    None,
    /// The replacement resource cannot be served, so the request is only blocked.
    Redirect(String),
    /// The query parameter to remove. Exceptions may leave it empty.
    RemoveParam(String),
}

/// Tells whether a line hides or changes page elements (`##`, `#@#`, `#?#`, `#$#`, `$$`...).
pub fn is_element_filter(line: &str) -> bool {
    if line.starts_with(['|', '@']) {
        return false;
    }
    line.contains("$$")
        || line.match_indices('#').any(|(position, _)| {
            line[position + 1..]
                .trim_start_matches(['@', '?', '$', '%'])
                .starts_with('#')
        })
}

/// `line` is trimmed and is not a `!` comment.
pub fn parse(line: &str) -> Line {
    if line.starts_with('#') || is_element_filter(line) {
        return Line::Other;
    }
    let line = line.split(" #").next().unwrap_or(line).trim_end();
    if let Some(filters) = hosts_line(line) {
        return if filters.is_empty() {
            Line::Other
        } else {
            Line::Network(filters)
        };
    }
    network(line).unwrap_or(Line::Unsupported)
}

/// Reads `0.0.0.0 host`. `None` if the line is something else.
fn hosts_line(line: &str) -> Option<Vec<Filter>> {
    let mut words = line.split_ascii_whitespace();
    let address: IpAddr = words.next()?.parse().ok()?;
    let mut names = words.peekable();
    names.peek()?;
    if !address.is_unspecified() && !address.is_loopback() {
        return None;
    }
    let is_remote =
        |name: &&str| name.contains('.') && *name != LOCAL_NAME && name.parse::<IpAddr>().is_err();
    let block = |name: &str| {
        let mut filter = Filter::new(false);
        filter.pattern = Pattern::Host(domains::normalize(name)?);
        Some(filter)
    };
    Some(names.filter(is_remote).filter_map(block).collect())
}

fn network(line: &str) -> Option<Line> {
    let (exception, text) = match line.strip_prefix("@@") {
        Some(text) => (true, text),
        None => (false, line),
    };
    let parts = options::split(text);
    let mut filter = Filter::new(exception);
    let mut disables = false;
    let mut hides_elements = false;
    for (negated, name, value) in parts.options {
        match name {
            "badfilter" if !negated => disables = true,
            _ if exception && is_element_option(name) => hides_elements = true,
            _ => filter.add_option(negated, name, value)?,
        }
    }
    if hides_elements && filter.types.is_empty() {
        return Some(Line::Other);
    }
    filter.pattern = pattern(parts.pattern, filter.match_case)?;
    Some(if disables {
        Line::Disable(filter)
    } else {
        Line::Network(vec![filter])
    })
}

/// Options of exceptions that only turn off the hiding of page elements.
fn is_element_option(name: &str) -> bool {
    matches!(
        name,
        "generichide" | "ghide" | "specifichide" | "shide" | "elemhide" | "ehide"
    )
}

impl Filter {
    fn new(exception: bool) -> Filter {
        Filter {
            exception,
            important: false,
            match_case: false,
            pattern: Pattern::Anything,
            types: Types::NONE,
            excluded_types: Types::NONE,
            third_party: None,
            from: Selection::default(),
            to: Selection::default(),
            methods: Selection::default(),
            modifier: Modifier::None,
        }
    }

    /// `None` if the option is unknown or cannot be expressed.
    fn add_option(&mut self, negated: bool, name: &str, value: Option<&str>) -> Option<()> {
        match (name, value) {
            ("third-party" | "3p", None) => self.third_party = Some(!negated),
            ("first-party" | "1p", None) => self.third_party = Some(negated),
            ("important", None) if !negated => self.important = true,
            ("match-case", None) if !negated => self.match_case = true,
            ("domain" | "from", Some(hosts)) if !negated => self.from.add_hosts(hosts)?,
            ("to", Some(hosts)) if !negated => self.to.add_hosts(hosts)?,
            ("denyallow", Some(hosts)) if !negated => self.to.exclude_hosts(hosts)?,
            ("method", Some(methods)) if !negated => self.add_methods(methods)?,
            // An exception to a redirection does not allow the request.
            ("redirect" | "rewrite", Some(resource)) if !negated && !self.exception => {
                self.modifier = Modifier::Redirect(resource.to_owned());
            }
            ("removeparam", value) if !negated => {
                let name = value.unwrap_or_default();
                let accepted = is_literal_param(name) || (name.is_empty() && self.exception);
                self.modifier = accepted.then(|| Modifier::RemoveParam(name.to_owned()))?;
            }
            // Text shown by other blockers.
            ("reason", _) => {}
            // Filler without a meaning.
            (name, None) if !name.is_empty() && name.bytes().all(|byte| byte == b'_') => {}
            (name, None) => {
                let types = Types::from_option(name)?;
                if negated {
                    self.excluded_types = self.excluded_types.with(types);
                } else {
                    self.types = self.types.with(types);
                }
            }
            _ => return None,
        }
        Some(())
    }

    fn add_methods(&mut self, value: &str) -> Option<()> {
        for item in value.split('|') {
            let (set, name) = match item.strip_prefix('~') {
                Some(name) => (&mut self.methods.excluded, name),
                None => (&mut self.methods.included, item),
            };
            let name = name.to_ascii_lowercase();
            if !METHODS.contains(&name.as_str()) {
                return None;
            }
            set.insert(name);
        }
        Some(())
    }
}

/// The name is also used in a `urlFilter`, where `*`, `^` and `|` have a meaning.
fn is_literal_param(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['/', '~'])
        && name
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !b"*^|&=#".contains(&byte))
}

fn pattern(text: &str, match_case: bool) -> Option<Pattern> {
    if text.len() > 2 && text.starts_with('/') && text.ends_with('/') {
        let source = &text[1..text.len() - 1];
        return regex::is_supported(source, match_case).then(|| Pattern::Regex(source.to_owned()));
    }
    if text.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let text = text.trim_end_matches('*');
    let text = match text.trim_start_matches('|') {
        rest if rest.starts_with('*') => rest.trim_start_matches(['*', '|']),
        _ => text,
    };
    let Some(address) = text.strip_prefix("||") else {
        return Some(match text {
            "" | "|" => Pattern::Anything,
            _ => Pattern::Url(escape(text)),
        });
    };
    let host_end = address
        .find(['/', '^', '*', '|', '?', ':', '&', '='])
        .unwrap_or(address.len());
    let (host, rest) = address.split_at(host_end);
    if rest == "^"
        && let Some(host) = domains::normalize(host)
    {
        return Some(Pattern::Host(host));
    }
    let host = if host.is_ascii() {
        host.to_owned()
    } else {
        domains::normalize(host)?
    };
    match host.len() + rest.len() {
        0 => Some(Pattern::Anything),
        _ => Some(Pattern::Url(format!("||{host}{}", escape(rest)))),
    }
}

/// Writes the non-ASCII characters as they appear in a URL.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            escaped.push(c);
        } else {
            for byte in c.encode_utf8(&mut [0; 4]).bytes() {
                escaped.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    escaped
}
