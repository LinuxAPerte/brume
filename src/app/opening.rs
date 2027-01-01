//! What a tab is opening, and why it could not.

use url::Url;

use crate::engine::{LoadError, requests::NewWindowRequest, sign_in::Credentials};

/// Why the interface is shown instead of the page.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Problem {
    Load {
        error: LoadError,
    },
    /// HTTPS-only mode: this unencrypted address was not opened.
    Unencrypted {
        address: String,
    },
    /// The process of the page stopped.
    Crashed,
    /// The filter lists name the page itself.
    Blocked {
        address: String,
    },
    /// The page pretends to be another one.
    Phishing {
        address: String,
    },
}

/// What the view must do as soon as it exists.
pub enum Pending {
    Open,
    Attach(NewWindowRequest),
}

/// Address being opened. Until it answers, the page on screen is still the previous one.
pub struct Target {
    pub url: String,
    /// What the user asked for, whatever the redirections. `None` when a page opened it: it could
    /// choose an address that never answers, to be taken for another site.
    pub asked: Option<String>,
    /// Unencrypted address that HTTPS-only mode replaced by this one.
    pub upgraded_from: Option<Url>,
    /// Link of a page of another site: this one must not receive the cookies that it keeps for its own links.
    pub is_foreign: bool,
    /// Name and password that the address held. They are only for its own site.
    pub credentials: Option<Credentials>,
}

impl Target {
    pub fn chosen(url: String) -> Self {
        Self {
            asked: Some(url.clone()),
            url,
            upgraded_from: None,
            is_foreign: false,
            credentials: None,
        }
    }
}
