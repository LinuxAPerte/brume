//! Passwords asked by the servers.

use percent_encoding::percent_decode_str;
use url::Url;

pub use super::backend::sign_in::SignInRequest;

/// Without `Debug`, so that nothing can print a password.
#[derive(serde::Deserialize)]
pub struct Credentials {
    pub(super) user: String,
    pub(super) password: String,
}

impl Credentials {
    /// Takes the name and the password out of an address. The engine would send them again and again,
    /// even once the user typed others.
    pub fn take_from(url: &mut Url) -> Option<Self> {
        let decode = |text: &str| percent_decode_str(text).decode_utf8_lossy().into_owned();
        let credentials = url.password().map(|password| Self {
            user: decode(url.username()),
            password: decode(password),
        });
        // Refused by the addresses that cannot hold any.
        let _ = url.set_username("");
        let _ = url.set_password(None);
        credentials
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_password_of_an_address_is_taken_out_of_it() {
        let take = |address: &str| {
            let mut url = Url::parse(address).unwrap();
            let taken = Credentials::take_from(&mut url).map(|taken| (taken.user, taken.password));
            (url.to_string(), taken)
        };
        assert_eq!(
            take("http://bob:p%40ss+1@nas.test/a?b#c"),
            (
                "http://nas.test/a?b#c".into(),
                Some(("bob".into(), "p@ss+1".into()))
            )
        );
        // The question asks for the password.
        assert_eq!(
            take("http://bob@nas.test/"),
            ("http://nas.test/".into(), None)
        );
        assert_eq!(
            take("file:///C:/a.html"),
            ("file:///C:/a.html".into(), None)
        );
    }
}
