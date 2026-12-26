//! What the user types stays in the page until they send it: finds a typed text in a request to another
//! site, even when the page has encoded, compressed or hashed it.

mod decode;
mod md5;

use std::collections::BTreeSet;

use aho_corasick::AhoCorasick;
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use sha2::{Sha256, Sha512};

/// From the one that does the least harm elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Email,
    Phone,
    Card,
    Password,
}

/// A text that waits in a field.
#[derive(Clone, PartialEq, Deserialize)]
pub struct Typed {
    pub kind: Kind,
    pub text: String,
    /// In milliseconds since 1970.
    pub at: i64,
}

/// The text never ends up in a message of the program.
impl std::fmt::Debug for Typed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(formatter, "{:?}", self.kind)
    }
}

/// The fields of a page.
#[derive(Clone)]
pub struct Source {
    pub site: String,
    pub typed: Vec<Typed>,
}

/// What a page wants to send to a site.
pub struct Message {
    pub site: String,
    pub address: String,
    pub body: Vec<u8>,
}

/// The kinds of text that each message gives to another site than the one of their field, which receives them
/// even inside the page of another one.
pub fn search(sources: &[Source], messages: &[Message]) -> Vec<BTreeSet<Kind>> {
    let seals = sources
        .iter()
        .filter_map(|source| Some((&source.site, Seal::new(&source.typed)?)));
    let seals: Vec<_> = seals.collect();
    let kinds = |message: &Message| {
        let others = seals.iter().filter(|(site, _)| **site != message.site);
        others
            .into_iter()
            .flat_map(|(_, seal)| seal.find(&message.address, &message.body))
            .collect()
    };
    messages.iter().map(kinds).collect()
}

/// A shorter text is found everywhere by chance.
const MIN_LENGTH: usize = 6;
/// A text can be encoded in what is itself encoded, and so on.
const MAX_LAYERS: usize = 4;

/// Texts to look for in the requests.
pub struct Seal {
    kinds: Vec<Kind>,
    /// Everything that gives a text away, without a difference between small and capital letters.
    forms: AhoCorasick,
}

impl Seal {
    /// `None` when there is nothing to protect.
    pub fn new<'a>(typed: impl IntoIterator<Item = &'a Typed>) -> Option<Self> {
        let (mut kinds, mut forms) = (Vec::new(), Vec::new());
        for Typed { kind, text, .. } in typed {
            for form in forms_of(*kind, text) {
                kinds.push(*kind);
                forms.push(form);
            }
        }
        if forms.is_empty() {
            return None;
        }
        let forms = AhoCorasick::builder()
            .ascii_case_insensitive(true)
            .build(forms)
            .ok()?;
        Some(Self { kinds, forms })
    }

    /// All the kinds of text that a request gives away. The name of the site itself says nothing.
    pub fn find(&self, address: &str, body: &[u8]) -> BTreeSet<Kind> {
        let path = address
            .split_once("://")
            .and_then(|(_, rest)| Some(&rest[rest.find(['/', '?'])?..]))
            .unwrap_or_default();
        let mut found = BTreeSet::new();
        self.look(path.as_bytes(), 0, &mut found);
        self.look(body, 0, &mut found);
        found
    }

    fn look(&self, content: &[u8], layer: usize, found: &mut BTreeSet<Kind>) {
        // One kind can be a part of another one.
        for place in self.forms.find_overlapping_iter(content) {
            found.insert(self.kinds[place.pattern().as_usize()]);
            if self.kinds.iter().all(|kind| found.contains(kind)) {
                return;
            }
        }
        if layer < MAX_LAYERS {
            for inside in decode::layers(content) {
                self.look(&inside, layer + 1, found);
            }
        }
    }
}

/// How a text can be written in a request, apart from what `decode` opens.
fn forms_of(kind: Kind, text: &str) -> Vec<Vec<u8>> {
    let text = text.trim();
    if matches!(kind, Kind::Phone | Kind::Card) {
        // Spaces and dots change, and so does what comes before the number in a country.
        let digits: String = text.chars().filter(char::is_ascii_digit).collect();
        let digits = digits.trim_start_matches('0');
        let digits = &digits[digits.len().saturating_sub(16)..];
        if digits.len() < 8 {
            return Vec::new();
        }
        return vec![
            text.into(),
            digits.into(),
            digits[digits.len() - 8..].into(),
        ];
    }
    if text.chars().count() < MIN_LENGTH {
        return Vec::new();
    }
    let mut forms = vec![text.as_bytes().to_vec()];
    // Advertisers compare people by the hash of their address in small letters.
    let small = text.to_lowercase();
    for text in [text, &small] {
        let text = text.as_bytes();
        for hash in [
            md5::hash(text).to_vec(),
            Sha1::digest(text).to_vec(),
            Sha256::digest(text).to_vec(),
            Sha512::digest(text).to_vec(),
        ] {
            forms.push(hex(&hash));
            forms.push(hash);
        }
        forms.push(hex(text));
    }
    forms
}

fn hex(bytes: &[u8]) -> Vec<u8> {
    let digits = bytes.iter().map(|byte| format!("{byte:02x}"));
    digits.collect::<String>().into_bytes()
}

/// Removes the `%40` of an address.
fn without_percents(text: &str) -> Vec<u8> {
    percent_decode_str(text).collect()
}

#[cfg(test)]
mod tests;
