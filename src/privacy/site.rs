//! A "site" is the unit used for every per-site choice: the registrable domain of a host
//! (`example.co.uk` for `www.example.co.uk`), or the host itself for IP addresses and local names.

use url::{Host, Url};

use super::suffixes;

pub fn site_of(url: &Url) -> Option<String> {
    match url.host()? {
        Host::Domain(host) => Some(site_of_host(host)),
        address => Some(address.to_string()),
    }
}

pub fn site_of_host(host: &str) -> String {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    match suffixes::domain(&host) {
        Some((domain, suffix)) if suffix.is_known => domain.to_owned(),
        _ => host,
    }
}

/// Tells whether a registered name can end like this one, such as `example.com`.
pub fn has_known_ending(host: &str) -> bool {
    suffixes::domain(host).is_some_and(|(_, suffix)| suffix.is_known)
}

/// Tells whether anyone can have a site under this name, like `co.uk` or `github.io`.
pub fn is_public_suffix(host: &str) -> bool {
    suffixes::suffix(host).is_some_and(|it| it.is_known && it.length == host.len())
}

/// Tells whether `host` is `site` or one of its subdomains.
pub fn belongs_to(host: &str, site: &str) -> bool {
    host.strip_suffix(site)
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(url: &str) -> Option<String> {
        site_of(&Url::parse(url).unwrap())
    }

    #[test]
    fn uses_the_registrable_domain() {
        assert_eq!(
            site("https://www.example.co.uk/a").as_deref(),
            Some("example.co.uk")
        );
        assert_eq!(
            site("https://open.spotify.com").as_deref(),
            Some("spotify.com")
        );
        assert_eq!(
            site("https://user.github.io").as_deref(),
            Some("user.github.io")
        );
    }

    #[test]
    fn names_in_every_language_are_separate_sites() {
        for (url, expected) in [
            ("https://www.a.公司.cn", "a.xn--55qx5d.cn"),
            ("https://b.公司.cn", "b.xn--55qx5d.cn"),
            ("https://www.пример.рф", "xn--e1afmkfd.xn--p1ai"),
            ("https://bücher.example.com", "example.com"),
        ] {
            assert_eq!(site(url).as_deref(), Some(expected), "{url}");
        }
        assert!(is_public_suffix("xn--55qx5d.cn") && is_public_suffix("xn--p1ai"));
    }

    #[test]
    fn keeps_addresses_and_local_names() {
        assert_eq!(site("http://127.0.0.1:8080").as_deref(), Some("127.0.0.1"));
        assert_eq!(site("http://[::1]/").as_deref(), Some("[::1]"));
        assert_eq!(site("http://localhost").as_deref(), Some("localhost"));
        assert_eq!(site("http://router.lan").as_deref(), Some("router.lan"));
        assert_eq!(site("about:blank"), None);
    }

    #[test]
    fn subdomains_belong_to_their_site() {
        assert!(belongs_to("example.com", "example.com"));
        assert!(belongs_to("a.b.example.com", "example.com"));
        assert!(!belongs_to("badexample.com", "example.com"));
        assert!(!belongs_to("example.com", "www.example.com"));
    }
}
