//! Which cookies of another browser can be taken. The engine must keep them exactly as they are written
//! here: otherwise one could reach another site than the one that the user chose, replace a cookie that is
//! already there, or stay after the import was undone.

use url::{Host, Url};

use super::Cookie;
use crate::privacy::site;

/// The cookie with its host written like the engine does, or nothing if it cannot be taken.
pub fn accepted(mut cookie: Cookie) -> Option<Cookie> {
    cookie.host = canonical_host(&cookie.host)?;
    let is_clean = |text: &str| !text.contains(|c: char| c.is_control() || c == ';');
    let is_unchanged = is_clean(&cookie.name)
        && is_clean(&cookie.value)
        && !cookie.name.contains('=')
        && is_canonical_path(&cookie.path);
    is_unchanged.then_some(cookie)
}

/// A point at the start means that the subdomains receive the cookie too.
fn canonical_host(text: &str) -> Option<String> {
    let (point, name) = match text.strip_prefix('.') {
        Some(name) => (".", name),
        None => ("", text),
    };
    match Host::parse(name).ok()? {
        Host::Domain(host) => {
            let is_shared =
                site::is_public_suffix(&host) || !point.is_empty() && !host.contains('.');
            // No site has such a name. Brume uses one for its own interface.
            let is_reserved = host.ends_with(".invalid");
            let is_usual = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
            let is_whole = host
                .split('.')
                .all(|label| !label.is_empty() && label.chars().all(is_usual));
            (is_whole && !is_shared && !is_reserved).then(|| format!("{point}{host}"))
        }
        address => point.is_empty().then(|| address.to_string()),
    }
}

fn is_canonical_path(path: &str) -> bool {
    path.starts_with('/')
        && Url::parse(&format!("https://site.invalid{path}")).is_ok_and(|url| url.path() == path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::SameSite;

    fn cookie(host: &str) -> Cookie {
        Cookie {
            name: "session".into(),
            value: "a=b".into(),
            host: host.into(),
            path: "/".into(),
            expires: 1,
            is_secure: true,
            is_http_only: true,
            same_site: SameSite::Lax,
        }
    }

    #[test]
    fn the_host_is_the_one_of_the_engine() {
        for (host, expected) in [
            ("example.com", Some("example.com")),
            (".Example.COM", Some(".example.com")),
            ("bücher.example", Some("xn--bcher-kva.example")),
            ("127.0.0.1", Some("127.0.0.1")),
            ("localhost", Some("localhost")),
            // What follows would be cut by the engine, and the start would receive the cookie.
            ("bank.com\0.chosen.com", None),
            ("bank.com/.chosen.com", None),
            ("bank.com?.chosen.com", None),
            ("bank.com#.chosen.com", None),
            ("bank.com\\.chosen.com", None),
            ("bank.com;.chosen.com", None),
            ("user@chosen.com", None),
            ("chosen.com:80", None),
            ("chosen.com.", None),
            ("..chosen.com", None),
            // Every site under these names would receive it.
            (".com", None),
            ("co.uk", None),
            (".github.io", None),
            (".lan", None),
            (".127.0.0.1", None),
            ("brume.invalid", None),
            ("", None),
        ] {
            let found = accepted(cookie(host)).map(|cookie| cookie.host);
            assert_eq!(found.as_deref(), expected, "{host:?}");
        }
    }

    #[test]
    fn nothing_is_left_for_the_engine_to_rewrite() {
        let with = |change: fn(&mut Cookie)| {
            let mut cookie = cookie("example.com");
            change(&mut cookie);
            accepted(cookie).is_some()
        };
        assert!(with(|cookie| cookie.path = "/a/b%20c".into()));
        assert!(!with(|cookie| cookie.path = String::new()));
        assert!(!with(|cookie| cookie.path = "/a/../b".into()));
        assert!(!with(|cookie| cookie.path = "/a b".into()));
        assert!(!with(|cookie| cookie.path = "/a?b".into()));
        assert!(!with(|cookie| cookie.path = "/a\0".into()));
        assert!(!with(|cookie| cookie.name = "a\0b".into()));
        assert!(!with(|cookie| cookie.name = "a=b".into()));
        assert!(!with(|cookie| cookie.value = "a; domain=.com".into()));
    }
}
