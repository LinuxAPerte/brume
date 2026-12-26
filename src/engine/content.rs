//! The files of the interface. The engine serves them from memory, at `ORIGIN`, which no page can reach.

pub use super::backend::content::ORIGIN;

pub struct Content {
    pub mime: &'static str,
    pub body: Vec<u8>,
}

pub type Source = Box<dyn Fn(&str) -> Option<Content>>;

/// What a view shows without the network. The source receives the whole address.
#[cfg(windows)]
pub struct Answers {
    /// Content security policy of every answer.
    pub policy: &'static str,
    pub source: Source,
}

/// Content security policy of every file. `build.rs` computes the SHA-256 of the only script and of the only style sheet:
/// nothing else runs in the interface, not even another file of the same address.
pub(super) const POLICY: &str = concat!(
    "default-src 'none'; script-src '",
    env!("BRUME_SCRIPT"),
    "'; style-src '",
    env!("BRUME_STYLE"),
    "'; img-src 'self'; font-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
);
