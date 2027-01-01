//! The sites that an extension reads, from the patterns of its manifest.

use std::collections::BTreeSet;

use crate::privacy::site::belongs_to;

/// Nobody reads a longer list. It counts as all the sites.
const MOST_SITES: usize = 500;
/// The pages that are files of the computer.
const LOCAL_FILES: &str = "file://";

#[derive(Debug, PartialEq)]
pub enum Sites {
    All,
    /// Such as `www.a.example`, or `*.a.example` with its subdomains.
    These(Vec<String>),
}

pub fn read<'a>(patterns: impl Iterator<Item = &'a str>) -> Sites {
    let mut sites = BTreeSet::new();
    for pattern in patterns {
        match site(pattern) {
            Some(site) if site == "*" => return Sites::All,
            Some(site) => drop(sites.insert(site)),
            None => {}
        }
        if sites.len() > MOST_SITES {
            return Sites::All;
        }
    }
    let is_apart = |site: &&String| {
        !sites
            .iter()
            .any(|other| other != *site && covers(other, site))
    };
    Sites::These(sites.iter().filter(is_apart).cloned().collect())
}

/// Tells whether the first one contains the second one.
pub fn covers(site: &str, other: &str) -> bool {
    match site.strip_prefix("*.") {
        Some(parent) => belongs_to(other.strip_prefix("*.").unwrap_or(other), parent),
        None => site == other,
    }
}

/// The host of a pattern such as `https://*.a.example/*`. `*` is for all the sites, and for what Brume does not understand.
/// The pages of the engine count for nothing: it does not open them to extensions.
fn site(pattern: &str) -> Option<String> {
    let all = Some("*".to_owned());
    let Some((scheme, rest)) = pattern.split_once("://") else {
        return all;
    };
    match scheme {
        "chrome" | "edge" => return None,
        "file" => return Some(LOCAL_FILES.into()),
        _ => {}
    }
    let host = rest.split('/').next().unwrap_or_default();
    let host = host.rsplit_once(':').map_or(host, |(host, _)| host);
    let name = host.strip_prefix("*.").unwrap_or(host);
    let is_known = |it: char| it.is_ascii_alphanumeric() || matches!(it, '-' | '.' | '_');
    // `*.com` is as good as all of them.
    let is_wide = name != host && !name.contains('.');
    if name.is_empty() || is_wide || !name.chars().all(is_known) {
        return all;
    }
    Some(host.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn these(patterns: &[&str]) -> Vec<String> {
        match read(patterns.iter().copied()) {
            Sites::All => vec!["*".into()],
            Sites::These(sites) => sites,
        }
    }

    #[test]
    fn all_the_sites_have_many_names() {
        for pattern in [
            "<all_urls>",
            "*://*/*",
            "http://*/*",
            "https://*/*",
            "https://*:443/a",
            "*://*.com/*",
            "https://w*w.a.example/",
            "https:///a",
            "all",
            "",
            "https://\u{202e}a.example/",
            "https://[::1]/*",
        ] {
            assert_eq!(these(&["https://a.example/*", pattern]), ["*"], "{pattern}");
        }
        let many: Vec<String> = (0..=MOST_SITES)
            .map(|it| format!("https://{it}.example/*"))
            .collect();
        assert_eq!(read(many.iter().map(String::as_str)), Sites::All);
        assert!(matches!(
            read(many[1..].iter().map(String::as_str)),
            Sites::These(_)
        ));
    }

    #[test]
    fn a_site_is_told_once() {
        assert_eq!(
            these(&[
                "https://*.YouTube.com/*",
                "http://www.youtube.com/watch",
                "*://youtube.com/*",
                "wss://a.example:8080/",
                "chrome://favicon/",
                "file:///*",
                "*://*.b.co.uk/*",
                "https://notyoutube.com/",
            ]),
            [
                "*.b.co.uk",
                "*.youtube.com",
                "a.example",
                "file://",
                "notyoutube.com"
            ]
        );
        assert!(these(&[]).is_empty());
    }

    #[test]
    fn a_site_covers_its_subdomains_only_with_a_star() {
        for (site, other, is_covered) in [
            ("*.a.example", "a.example", true),
            ("*.a.example", "www.a.example", true),
            ("*.a.example", "*.b.a.example", true),
            ("*.a.example", "nota.example", false),
            ("a.example", "www.a.example", false),
            ("a.example", "*.a.example", false),
            ("*.b.a.example", "*.a.example", false),
            ("file://", "file://", true),
        ] {
            assert_eq!(covers(site, other), is_covered, "{site} {other}");
        }
    }
}
