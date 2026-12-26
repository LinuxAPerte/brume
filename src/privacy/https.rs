//! HTTPS-only mode: decides what to do with an unencrypted address.

use std::collections::BTreeSet;

use url::{Host, Url};

use super::site::{belongs_to, site_of};

#[derive(Debug, PartialEq)]
pub enum Verdict {
    /// Encrypted, local, not a web address, or accepted by the user.
    Allow,
    /// Try this encrypted address instead.
    Upgrade(Url),
    /// The encrypted address leads back to the unencrypted one: ask the user.
    Unavailable,
}

#[derive(Debug, Default, Clone)]
pub struct HttpsRules {
    pub enabled: bool,
    /// Sites allowed without encryption until they are removed in the settings.
    pub exceptions: BTreeSet<String>,
    /// Sites allowed until the browser is closed.
    pub session_exceptions: BTreeSet<String>,
}

impl HttpsRules {
    /// `is_loop` tells that the encrypted version already sent the visitor back.
    pub fn check(&self, url: &Url, is_loop: bool) -> Verdict {
        if !self.enabled || url.scheme() != "http" || is_local(url) || self.is_exception(url) {
            return Verdict::Allow;
        }
        if is_loop {
            return Verdict::Unavailable;
        }
        match upgrade(url) {
            Some(secure) => Verdict::Upgrade(secure),
            None => Verdict::Unavailable,
        }
    }

    fn is_exception(&self, url: &Url) -> bool {
        site_of(url).is_some_and(|site| {
            self.exceptions.contains(&site) || self.session_exceptions.contains(&site)
        })
    }
}

fn upgrade(url: &Url) -> Option<Url> {
    let mut secure = url.clone();
    secure.set_scheme("https").ok()?;
    Some(secure)
}

/// Pages of this machine never cross a network.
pub fn is_local(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(host)) => belongs_to(host, "localhost"),
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    fn rules() -> HttpsRules {
        HttpsRules {
            enabled: true,
            ..Default::default()
        }
    }

    #[test]
    fn upgrades_unencrypted_addresses() {
        assert_eq!(
            rules().check(&url("http://example.com/a?b=1#c"), false),
            Verdict::Upgrade(url("https://example.com/a?b=1#c"))
        );
        assert_eq!(
            rules().check(&url("http://example.com:8080/"), false),
            Verdict::Upgrade(url("https://example.com:8080/"))
        );
        assert_eq!(
            rules().check(&url("http://192.168.1.1/"), false),
            Verdict::Upgrade(url("https://192.168.1.1/"))
        );
    }

    #[test]
    fn leaves_the_rest_alone() {
        for address in [
            "https://example.com/",
            "http://localhost:3000/",
            "http://a.localhost/",
            "http://127.0.0.1/",
            "http://[::1]/",
            "about:blank",
            "file:///c:/a.html",
        ] {
            assert_eq!(
                rules().check(&url(address), false),
                Verdict::Allow,
                "{address}"
            );
        }
        assert_eq!(
            HttpsRules::default().check(&url("http://example.com/"), false),
            Verdict::Allow
        );
    }

    #[test]
    fn stops_loops() {
        let address = url("http://example.com/");
        assert_eq!(rules().check(&address, true), Verdict::Unavailable);
    }

    #[test]
    fn exceptions_cover_the_whole_site_only() {
        let mut rules = rules();
        rules.exceptions.insert("example.com".into());
        rules.session_exceptions.insert("other.org".into());
        assert_eq!(
            rules.check(&url("http://www.example.com/"), false),
            Verdict::Allow
        );
        assert_eq!(
            rules.check(&url("http://other.org/"), false),
            Verdict::Allow
        );
        assert!(matches!(
            rules.check(&url("http://badexample.com/"), false),
            Verdict::Upgrade(_)
        ));
    }
}
