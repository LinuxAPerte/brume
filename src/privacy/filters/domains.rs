//! Hosts named by filters.

use std::collections::BTreeSet;

use url::Host;

/// What `example.*` stands for: the engine has no wildcard for public suffixes. These are the most
/// frequent ones in the lists, which use this form for sites that keep changing their address and
/// for sites with one address per country. A site under another suffix is not covered.
const COMMON_SUFFIXES: [&str; 54] = [
    "app", "at", "be", "biz", "ca", "cc", "ch", "click", "club", "co", "co.in", "co.jp", "co.uk",
    "com", "com.au", "com.br", "com.tr", "cz", "de", "dk", "es", "eu", "fi", "fr", "fun", "gg",
    "gr", "hu", "ie", "in", "info", "io", "it", "jp", "link", "live", "lol", "me", "net", "nl",
    "no", "online", "org", "pl", "pro", "pt", "ro", "ru", "se", "site", "to", "top", "tv", "xyz",
];

/// Values accepted and refused by an option such as `domain=a.example|~b.example`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Selection {
    pub included: BTreeSet<String>,
    pub excluded: BTreeSet<String>,
}

impl Selection {
    pub fn is_empty(&self) -> bool {
        self.included.is_empty() && self.excluded.is_empty()
    }

    /// Adds the hosts of an option value. `None` if the filter would then match more than its
    /// author wanted: an exclusion, or all the inclusions, cannot be expressed.
    pub fn add_hosts(&mut self, value: &str) -> Option<()> {
        let mut limited = false;
        for item in value.split('|') {
            if let Some(name) = item.strip_prefix('~') {
                self.excluded.extend(hosts(name)?);
            } else {
                limited = true;
                self.included.extend(hosts(item).into_iter().flatten());
            }
        }
        (!limited || !self.included.is_empty()).then_some(())
    }

    /// Adds the hosts of an option value where every name is an exclusion.
    pub fn exclude_hosts(&mut self, value: &str) -> Option<()> {
        for name in value.split('|') {
            self.excluded.extend(hosts(name)?);
        }
        Some(())
    }
}

fn hosts(name: &str) -> Option<Vec<String>> {
    let Some(entity) = name.strip_suffix(".*") else {
        return Some(vec![normalize(name)?]);
    };
    let entity = normalize(entity)?;
    let with_suffix = |suffix| format!("{entity}.{suffix}");
    Some(COMMON_SUFFIXES.into_iter().map(with_suffix).collect())
}

/// The host in the form used by the engine: lowercase ASCII, with brackets around an IPv6 address.
/// `None` if it is not a valid host.
pub fn normalize(name: &str) -> Option<String> {
    let name = if name.is_ascii() && !name.starts_with('[') {
        name.to_ascii_lowercase()
    } else {
        match Host::parse(name).ok()? {
            Host::Domain(domain) => domain,
            address => return Some(address.to_string()),
        }
    };
    let valid = name.len() <= 253 && name.split('.').all(is_label);
    valid.then_some(name)
}

fn is_label(label: &str) -> bool {
    (1..=63).contains(&label.len())
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection(value: &str) -> Option<Selection> {
        let mut selection = Selection::default();
        selection.add_hosts(value).map(|()| selection)
    }

    #[test]
    fn normalizes_hosts() {
        for (name, expected) in [
            ("Example.COM", Some("example.com")),
            ("bücher.example", Some("xn--bcher-kva.example")),
            ("my_host.example", Some("my_host.example")),
            ("192.0.2.1", Some("192.0.2.1")),
            ("com", Some("com")),
            ("", None),
            ("a..example", None),
            (".example", None),
            ("-a.example", None),
            ("a b.example", None),
            ("a.example/path", None),
            ("[::1]", Some("[::1]")),
            ("[::1", None),
        ] {
            assert_eq!(normalize(name).as_deref(), expected, "{name}");
        }
        assert_eq!(normalize(&"a".repeat(64)), None);
        assert_eq!(normalize(&"a.".repeat(130)), None);
    }

    #[test]
    fn separates_exclusions() {
        let found = selection("b.example|~c.example|a.example").unwrap();
        assert!(found.included.iter().eq(["a.example", "b.example"]));
        assert!(found.excluded.iter().eq(["c.example"]));
    }

    #[test]
    fn expands_entities() {
        let found = selection("shop.*").unwrap();
        assert_eq!(found.included.len(), COMMON_SUFFIXES.len());
        assert!(found.included.contains("shop.co.uk"));
    }

    #[test]
    fn never_widens_a_filter() {
        assert!(selection("/^ads/|a.example").is_some());
        assert_eq!(selection("/^ads/"), None);
        assert_eq!(selection("/^ads/|~a.example"), None);
        assert_eq!(selection("a.example|~/^ads/"), None);
    }
}
