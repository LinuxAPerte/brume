//! Opens the usual wrappings of a message, one layer at a time.

use std::io::Read;

use base64::{
    Engine,
    alphabet::{STANDARD, URL_SAFE},
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
};
use flate2::read::{DeflateDecoder, GzDecoder, ZlibDecoder};

/// A shorter word in base64 cannot hold a text worth protecting.
const MIN_WORD: usize = 8;
/// A small message can become huge.
const MAX_INFLATED: u64 = 8_000_000;

const ANY_PADDING: GeneralPurposeConfig = GeneralPurposeConfig::new()
    .with_decode_padding_mode(DecodePaddingMode::Indifferent)
    .with_decode_allow_trailing_bits(true);
const PLAIN: GeneralPurpose = GeneralPurpose::new(&STANDARD, ANY_PADDING);
const FOR_ADDRESSES: GeneralPurpose = GeneralPurpose::new(&URL_SAFE, ANY_PADDING);

/// What a message may hold inside. Empty when it is not wrapped.
pub fn layers(content: &[u8]) -> Vec<Vec<u8>> {
    if let Some(inflated) = inflate(content) {
        return vec![inflated];
    }
    let mut found = Vec::new();
    if let Ok(text) = std::str::from_utf8(content) {
        if text.contains('%') {
            found.push(super::without_percents(text));
        }
        if text.contains("\\u") {
            found.push(without_escapes(text));
        }
    }
    let words = content.split(|&byte| !is_base64(byte));
    let decoded: Vec<_> = words
        .filter(|word| word.len() >= MIN_WORD)
        .filter_map(decode)
        .flat_map(|word| word.into_iter().chain(*b"\n"))
        .collect();
    if !decoded.is_empty() {
        found.push(decoded);
    }
    found
}

fn inflate(content: &[u8]) -> Option<Vec<u8>> {
    let mut inflated = Vec::new();
    let read = match content {
        [0x1f, 0x8b, ..] => GzDecoder::new(content)
            .take(MAX_INFLATED)
            .read_to_end(&mut inflated),
        [0x78, 0x01 | 0x5e | 0x9c | 0xda, ..] => ZlibDecoder::new(content)
            .take(MAX_INFLATED)
            .read_to_end(&mut inflated),
        // Without a header, only what is not a text can be compressed.
        _ if std::str::from_utf8(content).is_err() => DeflateDecoder::new(content)
            .take(MAX_INFLATED)
            .read_to_end(&mut inflated),
        _ => return None,
    };
    // The beginning of a message that was cut is still worth reading.
    (!inflated.is_empty() && (read.is_ok() || inflated.len() > 64)).then_some(inflated)
}

fn is_base64(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'-' | b'_')
}

fn decode(word: &[u8]) -> Option<Vec<u8>> {
    // One letter too many holds less than a byte.
    let word = &word[..word.len() - usize::from(word.len() % 4 == 1)];
    PLAIN
        .decode(word)
        .or_else(|_| FOR_ADDRESSES.decode(word))
        .ok()
}

/// Reads the `\u0040` of the scripts.
fn without_escapes(text: &str) -> Vec<u8> {
    let mut parts = text.split("\\u");
    let mut plain = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let character = part
            .get(..4)
            .and_then(|code| u32::from_str_radix(code, 16).ok())
            .and_then(char::from_u32);
        match character {
            Some(character) => {
                plain.push(character);
                plain.push_str(&part[4..]);
            }
            None => plain.push_str(part),
        }
    }
    plain.into_bytes()
}
