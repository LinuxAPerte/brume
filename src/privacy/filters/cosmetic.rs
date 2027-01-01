//! Page elements to hide.

use std::{
    collections::HashSet,
    hash::{DefaultHasher, Hash, Hasher},
};

use adblock::cosmetic_filter_cache::ProceduralOrActionFilter;
use adblock::lists::ParseOptions;
use adblock::{Engine, FilterSet};

use super::options::{self, Parts};
use super::parse::{Line, Modifier, is_element_filter, parse};
use super::preprocess::active_lines;
use super::types::Types;
use crate::privacy::suffixes::{Given, give_to_adblock};

/// Address without specific filters, used to read the generic ones alone.
const GENERIC_PAGE: &str = "https://generic.invalid/";

const HIDE: &str = "display:none!important";

/// Functional pseudo-classes of CSS. Any other one is an extension that style sheets do not have,
/// such as `:has-text()`.
const CSS_FUNCTIONS: [&str; 14] = [
    "dir",
    "has",
    "host",
    "host-context",
    "is",
    "lang",
    "not",
    "nth-child",
    "nth-last-child",
    "nth-last-of-type",
    "nth-of-type",
    "part",
    "slotted",
    "where",
];

/// Functions that fetch a file.
const LOADING_FUNCTIONS: [&str; 5] = ["image", "image-set", "src", "url", "-webkit-image-set"];

/// Page element filters. Can be built on one thread and used on another.
pub struct Cosmetics {
    filters: Engine,
    /// Pages where nothing is hidden (`$elemhide`, `$document`).
    untouched_pages: Engine,
    /// Pages where only generic filters apply (`$specifichide`).
    generic_only_pages: Engine,
    /// Selectors cancelled on every site (`#@#.ad`).
    cancelled: HashSet<String>,
    _suffixes: Given,
}

impl Cosmetics {
    /// Reads the page element filters of `lists`, given as raw texts. Lines that cannot be expressed
    /// in CSS are ignored.
    pub fn new(lists: &[String]) -> Self {
        let suffixes = give_to_adblock();
        let mut filters = String::new();
        let mut untouched_pages = String::new();
        let mut generic_only_pages = String::new();
        let mut cancelled = HashSet::new();
        for line in lists.iter().flat_map(|list| active_lines(list)) {
            if is_element_filter(line) {
                if let Some(selector) = line.strip_prefix("#@#") {
                    cancelled.insert(selector.trim().to_owned());
                } else if is_css(line) {
                    filters.extend([line, "\n"]);
                }
            } else if let Some(exception) = line.strip_prefix("@@") {
                let pages = options::split(exception);
                let has = |names: &[&str]| {
                    let mut options = pages.options.iter();
                    options.any(|(negated, name, _)| !negated && names.contains(name))
                };
                if has(&["generichide", "ghide"]) {
                    filters.extend([page_exception(&pages), "\n".to_owned()]);
                }
                if has(&["elemhide", "ehide"]) || is_page_exception(line) {
                    untouched_pages.extend([page_exception(&pages), "\n".to_owned()]);
                }
                if has(&["specifichide", "shide"]) {
                    generic_only_pages.extend([page_exception(&pages), "\n".to_owned()]);
                }
            }
        }
        Self {
            filters: engine(filters),
            untouched_pages: engine(untouched_pages),
            generic_only_pages: engine(generic_only_pages),
            cancelled,
            _suffixes: suffixes,
        }
    }

    /// The same filters, without the time that it takes to read the lists again.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for engine in [
            &self.filters,
            &self.untouched_pages,
            &self.generic_only_pages,
        ] {
            let part = engine.serialize();
            bytes.extend((part.len() as u64).to_le_bytes());
            bytes.extend(part);
        }
        for selector in &self.cancelled {
            bytes.extend(selector.as_bytes());
            bytes.push(b'\n');
        }
        bytes
    }

    /// Reads what `to_bytes` gave. The caller knows that these bytes did not change.
    pub fn from_bytes(mut bytes: &[u8]) -> Option<Self> {
        let mut next = || {
            let (length, rest) = bytes.split_first_chunk()?;
            let (part, rest) =
                rest.split_at_checked(usize::try_from(u64::from_le_bytes(*length)).ok()?)?;
            bytes = rest;
            let mut engine = Engine::default();
            engine.deserialize(part).ok()?;
            Some(engine)
        };
        let (filters, untouched_pages, generic_only_pages) = (next()?, next()?, next()?);
        Some(Self {
            filters,
            untouched_pages,
            generic_only_pages,
            cancelled: std::str::from_utf8(bytes)
                .ok()?
                .lines()
                .map(str::to_owned)
                .collect(),
            _suffixes: give_to_adblock(),
        })
    }

    /// What the filters say of the page `url`, whatever its elements are.
    pub fn page(&self, url: &str) -> PageStyle {
        let is_web_page = url.starts_with("http://") || url.starts_with("https://");
        if !is_web_page || matches_page(&self.untouched_pages, url) {
            return PageStyle::default();
        }
        let mut page = self.filters.url_cosmetic_resources(url);
        if matches_page(&self.generic_only_pages, url) {
            page.procedural_actions.clear();
            page.hide_selectors.clear();
            if !page.generichide {
                let generic = self.filters.url_cosmetic_resources(GENERIC_PAGE);
                page.hide_selectors = generic.hide_selectors;
            }
        }
        let mut always: Vec<_> = page.hide_selectors.into_iter().collect();
        always.retain(|selector| {
            !page.exceptions.contains(selector) && !self.cancelled.contains(selector)
        });
        always.sort_unstable();
        let mut hasher = DefaultHasher::new();
        always.hash(&mut hasher);
        let mut styles: Vec<_> = page
            .procedural_actions
            .iter()
            .filter_map(|action| {
                let action: ProceduralOrActionFilter = serde_json::from_str(action).ok()?;
                let (selector, style) = action.as_css()?;
                Some(format!("{selector}{{{style}}}\n"))
            })
            .collect();
        styles.sort_unstable();
        PageStyle {
            fingerprint: hasher.finish(),
            always: Some(always),
            exceptions: (!page.generichide).then_some(page.exceptions),
            styles: styles.concat(),
        }
    }

    /// CSS hiding the elements of a page, when these classes and ids appear in it. Only the first one of a page also holds
    /// what does not depend on them. Empty if there is nothing more to hide.
    ///
    /// Each selector has its own rule: the engine drops a rule whose selector it does not know, and
    /// the others still apply.
    pub fn css_for(&self, page: &mut PageStyle, classes: &[String], ids: &[String]) -> String {
        let is_first = page.always.is_some();
        let mut selectors = page.always.take().unwrap_or_default();
        if let Some(exceptions) = &page.exceptions {
            let found = self
                .filters
                .hidden_class_id_selectors(classes, ids, exceptions);
            let found = found.into_iter();
            selectors.extend(found.filter(|selector| !self.cancelled.contains(selector)));
        }
        if selectors.is_empty() && !is_first {
            return String::new();
        }
        selectors.sort_unstable();
        let mut css = String::new();
        for selector in &selectors {
            css.extend([selector, "{", HIDE, "}\n"]);
        }
        // At equal weight the last rule wins: the styles of the site come after everything that hides.
        css + &page.styles
    }
}

/// What the filters say of a page. Kept with each frame, so that its next elements only bring what they add.
#[derive(Default)]
pub struct PageStyle {
    /// Selectors that do not depend on the elements, until the page has them.
    always: Option<Vec<String>>,
    /// Of these selectors, once they are gone.
    fingerprint: u64,
    /// Generic selectors that the site cancels. `None` when no generic filter applies.
    exceptions: Option<HashSet<String>>,
    /// Rules of the site that do something else than hiding.
    styles: String,
}

impl PageStyle {
    /// Tells whether the page that received the style sheet of the one needs nothing from the other.
    pub fn is_same(&self, other: &Self) -> bool {
        self.fingerprint == other.fingerprint
            && self.exceptions == other.exceptions
            && self.styles == other.styles
    }
}

fn engine(lines: String) -> Engine {
    let mut filters = FilterSet::new(false);
    filters.add_filter_list(lines, ParseOptions::default());
    Engine::new_with_filter_set(filters)
}

fn matches_page(pages: &Engine, url: &str) -> bool {
    pages.url_cosmetic_resources(url).generichide
}

/// Tells whether a line is a `$document` exception. With `$removeparam` or `$csp`, for example, this
/// option only names a type and does not concern the elements of the page.
fn is_page_exception(line: &str) -> bool {
    let filters = match parse(line) {
        Line::Network(filters) => filters,
        Line::Disable(filter) => vec![filter],
        Line::Unsupported | Line::Other => return false,
    };
    filters
        .iter()
        .any(|filter| filter.modifier == Modifier::None && filter.types.contains(Types::MAIN_FRAME))
}

/// Rewrites an exception with `$generichide`, the only option of this kind known by the crate. Each
/// engine then tells whether a page matches its own kind of exception.
fn page_exception(pages: &Parts) -> String {
    let mut line = format!("@@{}$generichide", pages.pattern);
    for (negated, name, value) in &pages.options {
        match (*name, value) {
            ("domain" | "from" | "to", Some(hosts)) if !negated => {
                line.push_str(&format!(",{name}={hosts}"));
            }
            ("badfilter", None) => line.push_str(",badfilter"),
            _ => {}
        }
    }
    line
}

/// Tells whether an element filter can be written in a style sheet without any effect on the rules
/// around it.
fn is_css(line: &str) -> bool {
    let after_domains = line.split_once('#').map(|(_, rest)| rest);
    let Some((kind, body)) = after_domains.and_then(|rest| rest.split_once('#')) else {
        return false;
    };
    let body = body.trim();
    let styled = body
        .strip_suffix(')')
        .and_then(|body| body.split_once(":style("));
    let (selector, style) = styled.unwrap_or((body, ""));
    matches!(kind, "" | "@" | "?" | "@?")
        && !selector.is_empty()
        && !selector.starts_with(['+', '^', '@', '>', '~', ','])
        && is_closed(selector, |before, function| {
            before.ends_with(':') && CSS_FUNCTIONS.contains(&function)
        })
        // A list must not make a page load anything. An escape could hide the name of a function.
        && !style.contains('\\')
        && is_closed(style, |_, function| !LOADING_FUNCTIONS.contains(&function))
}

/// Tells whether `text` closes all its quotes and brackets and has no block or comment.
/// `accepts` receives the text before a function, and its lowercase name.
fn is_closed(text: &str, accepts: impl Fn(&str, &str) -> bool) -> bool {
    if ["{", "}", "</", "/*", "<!"]
        .iter()
        .any(|end| text.contains(end))
    {
        return false;
    }
    let mut closers = Vec::new();
    let mut quote = None;
    let mut chars = text.char_indices();
    while let Some((position, c)) = chars.next() {
        match c {
            c if c.is_control() => return false,
            '\\' => {
                if chars.next().is_none() {
                    return false;
                }
            }
            _ if quote.is_some() => {
                if quote == Some(c) {
                    quote = None;
                }
            }
            '"' | '\'' => quote = Some(c),
            '[' => closers.push(']'),
            '(' => {
                let before = text[..position]
                    .trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '-');
                let function = text[before.len()..position].to_ascii_lowercase();
                if !accepts(before, &function) {
                    return false;
                }
                closers.push(')');
            }
            ')' | ']' if closers.pop() != Some(c) => return false,
            _ => {}
        }
    }
    closers.is_empty() && quote.is_none()
}

#[cfg(test)]
mod tests;
