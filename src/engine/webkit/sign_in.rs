//! Passwords asked by the servers, with the answers 401 and 407. Dropping a request without answering
//! refuses it.

use url::Url;
use webkit::prelude::*;

use crate::engine::sign_in::Credentials;

pub struct SignInRequest {
    /// What needs a password. Empty for a proxy: the engine gives it the name of the site behind it.
    pub address: String,
    request: webkit::AuthenticationRequest,
    is_answered: bool,
}

impl SignInRequest {
    /// `pages` are those that the view opens or shows.
    pub(super) fn new(pages: &[String], request: &webkit::AuthenticationRequest) -> Self {
        Self {
            address: server_of(request)
                .map(|(scheme, host, port)| address_of(pages, &scheme, &host, port))
                .unwrap_or_default(),
            request: request.clone(),
            is_answered: false,
        }
    }

    pub fn answer(mut self, credentials: &Credentials) {
        let credential = webkit::Credential::new(
            &credentials.user,
            &credentials.password,
            webkit::CredentialPersistence::ForSession,
        );
        self.is_answered = true;
        self.request.authenticate(Some(&credential));
    }
}

impl Drop for SignInRequest {
    fn drop(&mut self) {
        if self.is_answered {
            return;
        }
        if self.request.is_for_proxy() {
            self.request.cancel();
        } else {
            // Not `cancel`, which gives up the whole page: the site can say something to those who have no password.
            self.request.authenticate(None);
        }
    }
}

/// The page that the engine shows or, once it has told its first request, the one that it opens. When a page leads to another
/// site, `uri` stays the address of the first one until the other arrives.
pub(super) fn known_page(web: &webkit::WebView) -> Option<String> {
    let known = web.main_resource().and_then(|page| page.uri());
    known.or_else(|| web.uri()).map(Into::into)
}

/// Nothing for a proxy, or when the engine does not name the server.
fn server_of(request: &webkit::AuthenticationRequest) -> Option<(String, String, u16)> {
    let server = request
        .security_origin()
        .filter(|_| !request.is_for_proxy())?;
    Some((
        server.protocol()?.into(),
        server.host()?.into(),
        server.port(),
    ))
}

/// Whether the view knows no page of the server that asks.
pub(super) fn is_stranger(pages: &[String], request: &webkit::AuthenticationRequest) -> bool {
    server_of(request).is_some_and(|(scheme, host, port)| {
        !pages.iter().any(|page| serves(&scheme, &host, port, page))
    })
}

/// The scheme counts too: the password of an encrypted page must not leave without encryption, for an image of the same
/// server. The port is 0 when the address has none.
fn serves(scheme: &str, host: &str, port: u16, page: &str) -> bool {
    let bare = |host: &str| host.trim_matches(['[', ']']).to_ascii_lowercase();
    Url::parse(page).is_ok_and(|page| {
        page.scheme() == scheme
            && page.host_str().is_some_and(|name| bare(name) == bare(host))
            && [page.port(), page.port_or_known_default()]
                .contains(&Some(port).filter(|it| *it != 0))
    })
}

/// The engine only names the server. When it is the one of a page, the question is taken for the one of the page: this is the
/// address that Brume waits for.
fn address_of(pages: &[impl AsRef<str>], scheme: &str, host: &str, port: u16) -> String {
    let mut pages = pages.iter().map(AsRef::as_ref);
    match pages.find(|page| serves(scheme, host, port, page)) {
        Some(page) => page.to_owned(),
        None if port == 0 => format!("{scheme}://{host}/"),
        None => format!("{scheme}://{host}:{port}/"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_of_the_page_asks_for_the_page() {
        for (page, scheme, host, port) in [
            ("http://nas.test/files?a=1", "http", "nas.test", 0),
            ("https://nas.test/files", "https", "nas.test", 0),
            ("https://nas.test/files", "https", "nas.test", 443),
            ("https://nas.test:5001/files", "https", "nas.test", 5001),
            ("http://[::1]/files", "http", "::1", 0),
            ("http://[::1]:8080/files", "http", "::1", 8080),
        ] {
            assert_eq!(address_of(&[page], scheme, host, port), page);
        }
    }

    #[test]
    fn another_server_does_not_get_the_address_of_the_page() {
        let page = "https://nas.test/files";
        for (scheme, host, port, address) in [
            // The password would leave without encryption, under the name of an encrypted page.
            ("http", "nas.test", 0, "http://nas.test/"),
            ("http", "nas.test", 80, "http://nas.test:80/"),
            ("https", "nas.test", 8080, "https://nas.test:8080/"),
            ("https", "photos.nas.test", 0, "https://photos.nas.test/"),
        ] {
            assert_eq!(address_of(&[page], scheme, host, port), address);
        }
        assert_eq!(
            address_of(&["http://nas.test:8080/files"], "http", "nas.test", 0),
            "http://nas.test/"
        );
        assert_eq!(address_of(&[""], "http", "nas.test", 0), "http://nas.test/");
    }

    #[test]
    fn a_page_that_starts_asks_before_the_other_one_has_gone() {
        let pages = ["http://nas.test:81/files", "http://nas.test:82/photos"];
        for (port, address) in [(81, pages[0]), (82, pages[1]), (83, "http://nas.test:83/")] {
            assert_eq!(address_of(&pages, "http", "nas.test", port), address);
        }
    }
}
