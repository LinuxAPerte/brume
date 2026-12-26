//! The names under which anyone can have a site, such as `co.uk` or `github.io`: the Public Suffix List, from
//! <https://publicsuffix.org>, under the Mozilla Public License 2.0. `build.rs` makes the tables from `list.txt`.

use std::cmp::Ordering;

use adblock::url_parser::{ResolvesDomain, set_domain_resolver};

#[cfg(test)]
mod tests;

include!(concat!(env!("OUT_DIR"), "/suffixes.rs"));

/// What a name ends with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Suffix {
    /// In bytes, with the point that can end a whole name.
    pub length: usize,
    /// `false` when the list has nothing for this name: the suffix is then its last part.
    pub is_known: bool,
}

/// `table[n]` holds the sorted names of `n` bytes.
fn has(table: &[&str], name: &str) -> bool {
    let size = name.len();
    let names = table.get(size).map_or(&[][..], |names| names.as_bytes());
    let (mut start, mut end) = (0, names.len().checked_div(size).unwrap_or(0));
    while start < end {
        let middle = (start + end) / 2;
        match names[middle * size..][..size].cmp(name.as_bytes()) {
            Ordering::Less => start = middle + 1,
            Ordering::Equal => return true,
            Ordering::Greater => end = middle,
        }
    }
    false
}

/// The public suffix of a name in lower case.
pub fn suffix(name: &str) -> Option<Suffix> {
    let whole = name.strip_suffix('.').unwrap_or(name);
    let previous = |end: usize| whole[..end].rfind('.').map_or(0, |point| point + 1);
    let mut start = previous(whole.len());
    let mut found = (whole.len() - start, false);
    // What follows the first point of the name that is looked at.
    let mut parent = "";
    loop {
        let candidate = &whole[start..];
        if has(&EXCEPTIONS, candidate) {
            found = (parent.len(), true);
            break;
        }
        // The longest rule wins.
        if has(&NAMES, candidate) || has(&WILDCARDS, parent) {
            found = (candidate.len(), true);
        }
        if start == 0 || candidate.len() > NAMES.len() {
            break;
        }
        (parent, start) = (candidate, previous(start - 1));
    }
    let length = found.0 + name.len() - whole.len();
    (length > 0).then_some(Suffix {
        length,
        is_known: found.1,
    })
}

/// The part of a name that someone registered, such as `example.co.uk`, with what follows it.
pub fn domain(name: &str) -> Option<(&str, Suffix)> {
    let suffix = suffix(name)?;
    let rest = &name[..name.len().checked_sub(suffix.length + 1)?];
    let start = rest.rfind('.').map_or(0, |point| point + 1);
    (!rest.is_empty()).then_some((&name[start..], suffix))
}

/// The library of the page element filters has received this list. What uses the library holds this proof: without the
/// list, the library stops the program at the first page.
pub struct Given(());

/// Gives this list to the library of the page element filters, which would otherwise bring its own.
pub fn give_to_adblock() -> Given {
    // Refused when it was already given.
    let _ = set_domain_resolver(Box::new(Resolver));
    Given(())
}

struct Resolver;

impl ResolvesDomain for Resolver {
    fn get_host_domain(&self, host: &str) -> (usize, usize) {
        let length = match (is_name(host), domain(host), suffix(host)) {
            (true, Some((domain, _)), _) => domain.len(),
            (true, None, Some(suffix)) => suffix.length,
            _ => host.len(),
        };
        (host.len() - length, host.len())
    }

    fn is_public_suffix(&self, name: &str) -> bool {
        if is_name(name) {
            domain(name).is_none()
        } else {
            !name.contains('.')
        }
    }
}

/// Tells whether this is the name of a site, and not an address in numbers. The rules are the ones of the list
/// that comes with the library.
fn is_name(name: &str) -> bool {
    let name = name.strip_suffix('.').unwrap_or(name);
    let is_letter = |sign: char| !sign.is_ascii() || sign.is_ascii_alphanumeric();
    let is_part = |part: &str| {
        part.starts_with(is_letter)
            && part.ends_with(is_letter)
            && part.chars().all(|sign| is_letter(sign) || sign == '-')
            && part.chars().count() <= 63
    };
    let last = name.rsplit('.').next().unwrap_or_default();
    name.split('.').all(is_part) && last.parse::<f64>().is_err() && name.chars().count() <= 253
}
