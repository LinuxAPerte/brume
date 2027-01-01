//! The sites that an extension asks for, as the engine writes them.

use serde_json::{Map, Value};

use super::texts;

/// The engine takes an empty list of allowed addresses for every page: there is always one here.
pub struct Access {
    pub allowed: Vec<String>,
    pub blocked: Vec<String>,
}

impl Access {
    pub fn new(allowed: &[String], blocked: &[String]) -> Option<Self> {
        let written = |list: &[String]| list.iter().flat_map(|it| written(it)).collect::<Vec<_>>();
        let allowed = written(allowed);
        (!allowed.is_empty()).then(|| Self {
            allowed,
            blocked: written(blocked),
        })
    }

    /// Where the extension may add a style or a script by itself.
    pub fn of(manifest: &Map<String, Value>) -> Option<Self> {
        let list = ["permissions", "host_permissions"].map(|key| texts(manifest.get(key)));
        Self::new(&list.concat(), &[])
    }

    /// Keeps the part of `other` that is on these sites.
    pub fn keep(&self, other: &mut Self) -> bool {
        let is_mine = |wanted: &String| self.allowed.iter().any(|mine| covers(mine, wanted));
        other.allowed.retain(is_mine);
        !other.allowed.is_empty()
    }

    pub fn has(&self, address: &str) -> bool {
        self.allowed.iter().any(|pattern| fits(pattern, address))
    }
}

/// Only what Brume opens in a page: nothing for `file:` or `ftp:`, nor for what is not an address.
fn written(pattern: &str) -> Vec<String> {
    let rest = match pattern.split_once("://") {
        _ if pattern == "<all_urls>" => "*/*",
        Some(("*", rest)) => rest,
        Some(("http" | "https", _)) => return vec![pattern.to_owned()],
        _ => return Vec::new(),
    };
    ["http", "https"].map(|it| format!("{it}://{rest}")).into()
}

/// Whether every address of `wanted` is one of `mine`. In doubt, it is not.
fn covers(mine: &str, wanted: &str) -> bool {
    let parts = |pattern: &str| {
        let (scheme, rest) = pattern.split_once("://")?;
        let (host, path) = rest.split_once('/')?;
        Some([scheme, host, path].map(str::to_owned))
    };
    let (Some([scheme, host, path]), Some([its_scheme, its_host, _])) =
        (parts(mine), parts(wanted))
    else {
        return false;
    };
    let is_site = match host.strip_prefix("*.") {
        Some(parent) => {
            let site = its_host.strip_prefix("*.").unwrap_or(&its_host);
            site == parent || site.ends_with(&host[1..])
        }
        None => host == "*" || host == its_host,
    };
    scheme == its_scheme && path == "*" && is_site
}

/// `address` is a whole one, without what follows `#`.
fn fits(pattern: &str, address: &str) -> bool {
    let (Some((scheme, rest)), Ok(url)) = (pattern.split_once("://"), url::Url::parse(address))
    else {
        return false;
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, "*"));
    let site = url.host_str().unwrap_or_default();
    let is_site = match host.strip_prefix("*.") {
        Some(parent) => {
            let left = site.strip_suffix(parent);
            left.is_some_and(|left| left.is_empty() || left.ends_with('.'))
        }
        None => host == "*" || host == site,
    };
    scheme == url.scheme() && is_site && is_like(path, &address_path(&url))
}

fn address_path(url: &url::Url) -> String {
    url[url::Position::BeforePath..url::Position::AfterQuery]
        .trim_start_matches('/')
        .to_owned()
}

/// `*` stands for anything.
pub fn is_like(pattern: &str, text: &str) -> bool {
    let Some((start, rest)) = pattern.split_once('*') else {
        return pattern == text;
    };
    let Some(text) = text.strip_prefix(start) else {
        return false;
    };
    let ends = text.char_indices().map(|(at, _)| at).chain([text.len()]);
    ends.into_iter().any(|at| is_like(rest, &text[at..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_extension_only_gets_the_sites_that_it_asks_for() {
        let list = |list: &[&str]| list.iter().map(|it| (*it).to_owned()).collect::<Vec<_>>();
        let access = |patterns: &[&str]| Access::new(&list(patterns), &[]);
        let all = access(&["<all_urls>"]).unwrap();
        assert_eq!(all.allowed, ["http://*/*", "https://*/*"]);
        assert!(all.has("https://a.example/b?c"));
        assert!(!all.has("brume://interface/"));
        let some = access(&["*://*.a.example/news/*", "https://b.example/"]).unwrap();
        for address in [
            "http://a.example/news/",
            "https://x.y.a.example/news/1",
            "https://b.example/",
        ] {
            assert!(some.has(address), "{address}");
        }
        for address in [
            "https://aa.example/news/",
            "https://a.example/",
            "http://b.example/",
            "https://b.example/c",
            "",
        ] {
            assert!(!some.has(address), "{address}");
        }
        // The engine would take an empty list for every page.
        for nowhere in [&["file:///*"][..], &["ftp://a.example/*", "storage"], &[]] {
            assert!(access(nowhere).is_none(), "{nowhere:?}");
        }
    }

    fn access(sites: &[&str]) -> Access {
        let sites: Vec<_> = sites.iter().map(|&it| it.to_owned()).collect();
        Access::new(&sites, &[]).unwrap()
    }

    #[test]
    fn an_added_script_only_keeps_the_sites_of_its_extension() {
        let kept = |mine: &str, wanted: &str| {
            let mut wanted = access(&[wanted]);
            access(&[mine]).keep(&mut wanted).then_some(wanted.allowed)
        };
        let one = Some(vec!["https://a.org/*".to_owned()]);
        assert_eq!(kept("<all_urls>", "https://a.org/*"), one);
        assert_eq!(kept("*://*.a.org/*", "https://a.org/*"), one);
        assert!(kept("*://*.a.org/*", "https://*.b.a.org/*").is_some());
        assert_eq!(kept("https://a.org/*", "*://a.org/*"), one);
        for wanted in ["<all_urls>", "https://*.a.org/*", "https://ba.org/*"] {
            assert_eq!(kept("https://a.org/*", wanted), None);
        }
        assert_eq!(kept("https://*.a.org/*", "https://ba.org/*"), None);
    }
}
