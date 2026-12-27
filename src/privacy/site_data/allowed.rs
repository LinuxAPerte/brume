//! Matches the names used by the engine in its files against the allowed sites.

use url::Url;

use crate::privacy::site::{site_of, site_of_host};

/// Alone in the list, it allows every site. No site can have this name, even one that the user types.
pub const EVERY_SITE: &str = "/";

pub struct AllowedSites<'a>(pub &'a [String]);

impl AllowedSites<'_> {
    fn has_site(&self, site: &String) -> bool {
        self.0 == [EVERY_SITE] || self.0.contains(site)
    }

    pub fn has_host(&self, host: &str) -> bool {
        self.has_site(&site_of_host(host))
    }

    /// `origin` must be written exactly like `https://host` or `https://host:port`. Everything else
    /// is refused, in particular the `https://host/^0https://top` form of partitioned data.
    pub fn has_origin(&self, origin: &str) -> bool {
        Url::parse(origin).is_ok_and(|url| {
            matches!(url.scheme(), "http" | "https")
                && url.origin().ascii_serialization() == origin
                && site_of(&url).is_some_and(|site| self.has_site(&site))
        })
    }

    /// `name` is an origin in the form used for folder names: `https_host_port`, where the port is 0
    /// for the default one and where `:` is replaced in IPv6 addresses.
    pub fn has_folder_origin(&self, name: &str) -> bool {
        let Some((scheme, rest)) = name.split_once('_') else {
            return false;
        };
        let Some((host, port)) = rest.rsplit_once('_') else {
            return false;
        };
        let host = if host.starts_with('[') {
            host.replace('_', ":")
        } else {
            host.to_owned()
        };
        matches!(scheme, "http" | "https") && port.parse::<u16>().is_ok() && self.has_host(&host)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allow(sites: &[&str]) -> Vec<String> {
        sites.iter().map(|site| site.to_string()).collect()
    }

    #[test]
    fn every_site_is_still_a_site() {
        let sites = allow(&[EVERY_SITE]);
        let allowed = AllowedSites(&sites);
        assert!(allowed.has_host("a.example.com") && allowed.has_origin("https://a.example.com"));
        assert!(allowed.has_folder_origin("https_a.example.com_0"));
        // What belongs to a site inside another one stays out, like for a chosen site.
        assert!(!allowed.has_origin("https://a.example.com/^0https://b.example"));
        assert!(!allowed.has_origin("devtools://devtools"));
        // `https://*` is an address.
        assert!(!AllowedSites(&allow(&["*"])).has_host("example.com"));
    }

    #[test]
    fn hosts_match_by_site() {
        let sites = allow(&[
            "example.com",
            "github.io",
            "localhost",
            "127.0.0.1",
            "[::1]",
        ]);
        let allowed = AllowedSites(&sites);
        for host in [
            "example.com",
            "www.example.com",
            "localhost",
            "127.0.0.1",
            "[::1]",
        ] {
            assert!(allowed.has_host(host), "{host}");
        }
        for host in [
            "badexample.com",
            "example.com.evil.net",
            "example.co",
            "user.github.io",
            "app.localhost",
            "com",
            "",
        ] {
            assert!(!allowed.has_host(host), "{host}");
        }
    }

    #[test]
    fn origins_are_strict() {
        let sites = allow(&["example.com", "[::1]"]);
        let allowed = AllowedSites(&sites);
        for origin in [
            "https://example.com",
            "http://www.example.com:8080",
            "http://[::1]:8080",
        ] {
            assert!(allowed.has_origin(origin), "{origin}");
        }
        for origin in [
            "https://badexample.com",
            "https://example.com/",
            "https://example.com/^0https://tracker.net",
            "https://tracker.net/^0https://example.com",
            "https://example.com/^31",
            "https://tracker.net@example.com",
            "chrome-extension://example.com",
            "file://example.com",
            "example.com",
            "",
        ] {
            assert!(!allowed.has_origin(origin), "{origin}");
        }
    }

    #[test]
    fn folder_names_are_origins() {
        let sites = allow(&["example.com", "my_host", "[::1]"]);
        let allowed = AllowedSites(&sites);
        for name in [
            "https_example.com_0",
            "http_www.example.com_8080",
            "http_my_host_0",
            "http_[__1]_8080",
        ] {
            assert!(allowed.has_folder_origin(name), "{name}");
        }
        for name in [
            "https_badexample.com_0",
            "https_example.com",
            "https_example.com_x",
            "chrome-extension_example.com_0",
            "example.com",
            "",
        ] {
            assert!(!allowed.has_folder_origin(name), "{name}");
        }
    }
}
