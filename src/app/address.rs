//! Turns what is typed in the address bar into an address or a search.

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use url::{Host, Url};

use crate::{
    privacy::{https::is_local, site::has_known_ending},
    storage::searching::search,
};

/// Schemes a user may open by typing them.
const SCHEMES: &[&str] = &["http", "https", "file"];

/// What is already encoded in a name or a password stays as it is.
const IN_IDENTITY: &AsciiSet = &NON_ALPHANUMERIC.remove(b'%');

/// Address of a text, or its search at the address `engine`. Returns `None` when there is nothing to open, or when a
/// password would be searched.
pub fn resolve(input: &str, engine: &str) -> Option<Url> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    if input == "about:blank" {
        return Url::parse(input).ok();
    }
    as_address(input).or_else(|| {
        (!holds_password(input))
            .then(|| search(input, engine))
            .flatten()
    })
}

/// Site named in a list of the settings, typed as an address or as a name.
pub fn site_from_input(input: &str) -> Option<String> {
    let url = as_address(input.trim())?;
    crate::privacy::site::site_of(&url)
}

/// Address meant by a text, or `None` when it can only be searched.
pub fn as_address(input: &str) -> Option<Url> {
    if let Some(path) = local_path(input) {
        return Some(path);
    }
    let (scheme, rest) = split_scheme(input);
    if let Some(scheme) = scheme {
        let is_known = SCHEMES
            .iter()
            .any(|known| scheme.eq_ignore_ascii_case(known));
        let url = Url::parse(input).ok().or_else(|| {
            let identity = Identity::find(rest)?;
            identity.address(scheme)
        });
        return url.filter(|_| is_known);
    }
    if input.contains(char::is_whitespace) {
        return None;
    }
    let identity = Identity::find(rest);
    let host = input.split(['/', '?', '#']).next()?;
    if identity.is_none() && (host.is_empty() || host.contains('@')) {
        return None;
    }
    let parse = |scheme: &str| match &identity {
        Some(identity) => identity.address(scheme),
        None => Url::parse(&format!("{scheme}://{input}")).ok(),
    };
    let url = parse("https")?;
    if is_local(&url) {
        return parse("http");
    }
    let is_address = match &identity {
        Some(identity) => identity.leads_to(&url),
        None => looks_like_host(host, &url),
    };
    is_address.then_some(url)
}

/// Tells whether a text that is not an address still looks like one with a password, which must not
/// reach the search engine.
pub fn holds_password(input: &str) -> bool {
    let (scheme, rest) = split_scheme(input.trim());
    let Some(identity) = Identity::find(rest) else {
        return false;
    };
    // Without `http://`, words separated by spaces are a search such as `site:a.test bob@b.test`.
    let is_text = scheme.is_none() && identity.has_spaces();
    let is_version = identity
        .address("https")
        .is_some_and(|url| !identity.leads_to(&url) && url.domain().is_none());
    !is_text && !is_version
}

/// Separates `http` from what follows `://`.
fn split_scheme(input: &str) -> (Option<&str>, &str) {
    let is_scheme = |text: &str| {
        let text = text.strip_prefix("view-source:").unwrap_or(text);
        text.chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    };
    match input.split_once("://") {
        Some((scheme, rest)) if is_scheme(scheme) => (Some(scheme), rest),
        _ => (None, input),
    }
}

/// The parts of `name:password@site`. A mail address has no password.
struct Identity<'a> {
    name: &'a str,
    password: &'a str,
    /// With the path.
    site: &'a str,
}

impl<'a> Identity<'a> {
    fn find(text: &'a str) -> Option<Self> {
        let host = text.split(['/', '?', '#']).next()?;
        let end = match host.rfind('@') {
            Some(end) => end,
            // `example.com:80/@bob` has no password, but one can hold a `/` that should be encoded.
            None if Url::parse(&format!("https://{text}")).is_ok() => return None,
            None => text.find('@')?,
        };
        let (name, password) = text[..end].split_once(':')?;
        if password.is_empty() || name.eq_ignore_ascii_case("mailto") {
            return None;
        }
        Some(Self {
            name,
            password,
            site: &text[end + 1..],
        })
    }

    fn has_spaces(&self) -> bool {
        [self.name, self.password]
            .iter()
            .any(|part| part.contains(char::is_whitespace))
    }

    fn address(&self, scheme: &str) -> Option<Url> {
        let encode = |text| utf8_percent_encode(text, IN_IDENTITY).to_string();
        let (name, password) = (encode(self.name), encode(self.password));
        Url::parse(&format!("{scheme}://{name}:{password}@{}", self.site)).ok()
    }

    /// `npm:react@18` names a version: the parser would open 0.0.0.18.
    fn leads_to(&self, url: &Url) -> bool {
        let host = self.site.split(['/', '?', '#']).next().unwrap_or_default();
        match url.host() {
            Some(Host::Ipv4(address)) => address.is_private() || looks_like_host(host, url),
            Some(_) => true,
            None => false,
        }
    }
}

/// Address of a file of this machine, written the way its system does.
fn local_path(input: &str) -> Option<Url> {
    let bytes = input.as_bytes();
    let has_drive = bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == b":\\";
    let is_path = if cfg!(windows) {
        has_drive || input.starts_with("\\\\")
    } else {
        // `/word` is more often a search than a file.
        input.starts_with('/') && std::path::Path::new(input).exists()
    };
    is_path.then(|| Url::from_file_path(input).ok()).flatten()
}

/// `3.14` or `node.js` are searches, `example.com` and `router.lan:8080` are addresses.
fn looks_like_host(typed: &str, url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let typed_host = typed.split(':').next().unwrap_or_default();
    if matches!(url.host(), Some(Host::Ipv4(_) | Host::Ipv6(_))) {
        // The parser also accepts short forms such as `3.14` for 3.0.0.14.
        return typed.starts_with('[') || typed_host.split('.').count() == 4;
    }
    let has_port = typed
        .rsplit_once(':')
        .is_some_and(|(_, port)| port.parse::<u16>().is_ok());
    let known_ending = has_known_ending(host);
    let local_ending = [".lan", ".local", ".home", ".internal", ".test"]
        .iter()
        .any(|ending| host.ends_with(ending) && host.len() > ending.len());
    known_ending || local_ending || has_port
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(input: &str) -> Option<Url> {
        super::resolve(input, "https://duckduckgo.com/?q=%s")
    }

    fn open(input: &str) -> String {
        resolve(input).unwrap().into()
    }

    #[test]
    fn addresses() {
        assert_eq!(open("example.com"), "https://example.com/");
        assert_eq!(
            open("  Example.com/Path?q=1 "),
            "https://example.com/Path?q=1"
        );
        assert_eq!(open("http://example.com"), "http://example.com/");
        assert_eq!(
            open("https://example.com:8443/a"),
            "https://example.com:8443/a"
        );
        assert_eq!(open("sub.example.co.uk"), "https://sub.example.co.uk/");
        assert_eq!(open("café.fr"), "https://xn--caf-dma.fr/");
        assert_eq!(open("192.168.1.1"), "https://192.168.1.1/");
        assert_eq!(open("[2001:db8::1]"), "https://[2001:db8::1]/");
        assert_eq!(open("nas.lan"), "https://nas.lan/");
        assert_eq!(open("nas:5000/x"), "https://nas:5000/x");
        assert_eq!(open("about:blank"), "about:blank");
        assert_eq!(
            open("example.com:80/@bob?next=http://b.test"),
            "https://example.com:80/@bob?next=http://b.test"
        );
        assert_eq!(open("[2001:db8::1]/@bob"), "https://[2001:db8::1]/@bob");
        assert_eq!(open("bob:pass@nas.lan/a"), "https://bob:pass@nas.lan/a");
        assert_eq!(open("bob:pass@nas"), "https://bob:pass@nas/");
        assert_eq!(open("bob:pass@127.0.0.1:80/"), "http://bob:pass@127.0.0.1/");
    }

    #[test]
    fn passwords_are_never_searched() {
        for (input, address) in [
            ("bob:a/b@nas.lan/c", "https://bob:a%2Fb@nas.lan/c"),
            ("bob:a#b@nas.lan", "https://bob:a%23b@nas.lan/"),
            ("bob:a?b@nas.lan", "https://bob:a%3Fb@nas.lan/"),
            ("bob:a://b@nas.lan", "https://bob:a%3A%2F%2Fb@nas.lan/"),
            ("http://bob:a/b@nas.lan/", "http://bob:a%2Fb@nas.lan/"),
            ("HTTP://bob:a b@nas.lan/", "http://bob:a%20b@nas.lan/"),
            (
                "bob:a@nas.lan/?next=http://b.test",
                "https://bob:a@nas.lan/?next=http://b.test",
            ),
            ("bob:a%2Fb@nas.lan", "https://bob:a%2Fb@nas.lan/"),
            ("bob:a@10.1", "https://bob:a@10.0.0.1/"),
        ] {
            assert_eq!(open(input), address, "{input}");
        }
        for input in [
            "ftp://bob:a@nas.lan/",
            "ssh://bob:a@nas.lan",
            "view-source:http://bob:a@nas.lan/",
            "bob:a@nas.lan:99999",
            "http://bob:a@nas.lan:99999/",
            "bob:a@nas.lan is down",
            "bob:a/b@",
        ] {
            assert_eq!(resolve(input), None, "{input}");
            assert!(holds_password(input), "{input}");
        }
    }

    #[test]
    fn this_machine() {
        assert_eq!(open("localhost:3000"), "http://localhost:3000/");
        assert_eq!(open("127.0.0.1/a"), "http://127.0.0.1/a");
        assert_eq!(open("127.0.0.1:443/a"), "http://127.0.0.1:443/a");
        if cfg!(windows) {
            assert_eq!(open("C:\\a b\\page.html"), "file:///C:/a%20b/page.html");
            assert_eq!(open(r"\\server\a\page.html"), "file://server/a/page.html");
        } else {
            assert_eq!(open("/usr/bin/env"), "file:///usr/bin/env");
            assert_eq!(resolve("/usr/bin/no such file").unwrap().scheme(), "https");
        }
    }

    #[test]
    fn searches() {
        for (input, query) in [
            ("rust", "rust"),
            ("3.14", "3.14"),
            ("main.rs is a file", "main.rs+is+a+file"),
            ("what is example.com", "what+is+example.com"),
            ("c++ & c#", "c%2B%2B+%26+c%23"),
            ("javascript:alert(1)", "javascript%3Aalert%281%29"),
            ("edge://settings", "edge%3A%2F%2Fsettings"),
            ("user@example.com", "user%40example.com"),
            ("user@localhost", "user%40localhost"),
            ("/example.com", "%2Fexample.com"),
            ("mailto:user@example.com", "mailto%3Auser%40example.com"),
            ("npm:react@18", "npm%3Areact%4018"),
            ("npm:@types/node@22", "npm%3A%40types%2Fnode%4022"),
            ("site:a.test bob@b.test", "site%3Aa.test+bob%40b.test"),
            ("ftp://nas.lan/", "ftp%3A%2F%2Fnas.lan%2F"),
            ("node.js", "node.js"),
            ("été", "%C3%A9t%C3%A9"),
        ] {
            assert_eq!(
                open(input),
                format!("https://duckduckgo.com/?q={query}"),
                "{input}"
            );
        }
    }

    #[test]
    fn sites_of_the_settings() {
        assert_eq!(
            site_from_input(" https://www.example.com/a "),
            Some("example.com".into())
        );
        assert_eq!(
            site_from_input("open.spotify.com"),
            Some("spotify.com".into())
        );
        assert_eq!(site_from_input("not a site"), None);
        assert_eq!(site_from_input(""), None);
    }

    #[test]
    fn nothing_to_open() {
        assert_eq!(resolve("   "), None);
        assert!(!holds_password("   "));
    }
}
