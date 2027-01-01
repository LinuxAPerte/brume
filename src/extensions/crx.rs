//! The signatures of a `.crx` file, in its third format. Chromium does the same in `components/crx_file/crx_verifier.cc`.

#[cfg(test)]
mod tests;

use ring::signature::{
    ECDSA_P256_SHA256_ASN1, RSA_PKCS1_1024_8192_SHA256_FOR_LEGACY_USE_ONLY, UnparsedPublicKey,
    VerificationAlgorithm,
};
use sha2::{Digest, Sha256};

use super::{links::KeyHash, package::Refusal};

const START: &[u8] = b"Cr24\x03\0\0\0";
/// What is signed starts with these words.
const CONTEXT: &[u8] = b"CRX3 SignedData\0";
/// The stores write 1,300 bytes and three signatures. Each one costs a reading of the whole file.
const LONGEST_HEADER: usize = 20_000;
const MOST_PROOFS: usize = 8;

/// Fields of the header.
const RSA_PROOF: u64 = 2;
const ECDSA_PROOF: u64 = 3;
const SIGNED_DATA: u64 = 10_000;
/// The list of the files that Google adds to its own extensions. The signatures above are enough.
const CONTENTS: u64 = 4;

/// The names of the two kinds of keys, inside the keys. The first one has no parameter, the second one tells its curve.
const RSA: &[u8] = b"\x06\x09\x2a\x86\x48\x86\xf7\x0d\x01\x01\x01\x05\x00";
const P256: &[u8] = b"\x06\x07\x2a\x86\x48\xce\x3d\x02\x01\x06\x08\x2a\x86\x48\xce\x3d\x03\x01\x07";

pub struct Signed {
    pub id: String,
    /// The public key that gives this identifier.
    pub key: Vec<u8>,
    /// Where the archive starts in the file.
    pub archive: usize,
}

struct Proof<'a> {
    key: &'a [u8],
    signature: &'a [u8],
    is_rsa: bool,
}

/// Checks every signature. One must come from the key of the identifier, and one from the key of the store if there is one.
pub fn check(file: &[u8], store: Option<KeyHash>) -> Result<Signed, Refusal> {
    let (header, archive) = split(file).ok_or(Refusal::Damaged)?;
    let (proofs, data) = read(header).ok_or(Refusal::Damaged)?;
    let [(1, id)] = fields(data).ok_or(Refusal::Damaged)?[..] else {
        return Err(Refusal::Damaged);
    };
    let own = proofs
        .iter()
        .find(|proof| Sha256::digest(proof.key)[..16] == *id);
    let own = own.ok_or(Refusal::Signature)?;
    if store.is_some_and(|store| proofs.iter().all(|proof| hash(proof.key) != store)) {
        return Err(Refusal::NotFromStore);
    }
    // `ring` wants what is signed in one piece.
    let length = (data.len() as u32).to_le_bytes();
    let signed = [CONTEXT, &length, data, archive].concat();
    if !proofs.iter().all(|proof| proof.is_valid(&signed)) {
        return Err(Refusal::Signature);
    }
    Ok(Signed {
        id: letters(id),
        key: own.key.to_vec(),
        archive: file.len() - archive.len(),
    })
}

/// The identifier that the engine gives to the extension of this key.
pub fn id_of(key: &[u8]) -> String {
    letters(&Sha256::digest(key)[..16])
}

fn letters(id: &[u8]) -> String {
    let halves = id.iter().flat_map(|byte| [byte >> 4, byte & 15]);
    halves.map(|half| char::from(b'a' + half)).collect()
}

pub fn hash(key: &[u8]) -> String {
    let bytes = Sha256::digest(key);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn split(file: &[u8]) -> Option<(&[u8], &[u8])> {
    let (length, rest) = file.strip_prefix(START)?.split_first_chunk()?;
    let length = u32::from_le_bytes(*length) as usize;
    (length <= LONGEST_HEADER).then(|| rest.split_at_checked(length))?
}

/// The signatures of a header, and what they sign besides the archive. A field that Brume does not know refuses the file.
fn read(header: &[u8]) -> Option<(Vec<Proof<'_>>, &[u8])> {
    let mut proofs = Vec::new();
    let mut data = None;
    for (field, value) in fields(header)? {
        match field {
            RSA_PROOF | ECDSA_PROOF if proofs.len() < MOST_PROOFS => {
                let [(1, key), (2, signature)] = fields(value)?[..] else {
                    return None;
                };
                let is_rsa = field == RSA_PROOF;
                proofs.push(Proof {
                    key,
                    signature,
                    is_rsa,
                });
            }
            SIGNED_DATA if data.is_none() => data = Some(value),
            CONTENTS => {}
            _ => return None,
        }
    }
    Some((proofs, data?))
}

/// The fields of a message of Protocol Buffers. All those of a header are made of bytes.
fn fields(mut message: &[u8]) -> Option<Vec<(u64, &[u8])>> {
    let mut fields = Vec::new();
    while !message.is_empty() {
        let kind = number(&mut message)?;
        let length = number(&mut message)?;
        let (value, rest) = message.split_at_checked(usize::try_from(length).ok()?)?;
        message = rest;
        fields.push((kind.checked_sub(2)? / 8, value));
        if kind % 8 != 2 {
            return None;
        }
    }
    Some(fields)
}

fn number(message: &mut &[u8]) -> Option<u64> {
    let mut number = 0;
    for shift in [0, 7, 14, 21, 28] {
        let (byte, rest) = message.split_first()?;
        *message = rest;
        number |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(number);
        }
    }
    None
}

impl Proof<'_> {
    fn is_valid(&self, signed: &[u8]) -> bool {
        // The key of the author of Tampermonkey has 1,024 bits. The one of the store is stronger.
        let (name, algorithm): (_, &dyn VerificationAlgorithm) = match self.is_rsa {
            true => (RSA, &RSA_PKCS1_1024_8192_SHA256_FOR_LEGACY_USE_ONLY),
            false => (P256, &ECDSA_P256_SHA256_ASN1),
        };
        bare(self.key, name).is_some_and(|key| {
            let key = UnparsedPublicKey::new(algorithm, key);
            key.verify(signed, self.signature).is_ok()
        })
    }
}

/// The key without the envelope that tells its kind (`SubjectPublicKeyInfo`).
fn bare<'a>(key: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    let (envelope, []) = der(key, 0x30)? else {
        return None;
    };
    let (found, rest) = der(envelope, 0x30)?;
    let (bits, []) = der(rest, 0x03)? else {
        return None;
    };
    // The first byte tells how many bits are missing from the last one.
    bits.strip_prefix(&[0]).filter(|_| found == name)
}

/// The content of the value of this kind, and what follows it.
fn der(bytes: &[u8], kind: u8) -> Option<(&[u8], &[u8])> {
    let (&[found, length], rest) = bytes.split_first_chunk()?;
    let (length, rest) = match length {
        0..=0x7f => (length.into(), rest),
        0x81 => rest
            .split_first()
            .map(|(length, rest)| (usize::from(*length), rest))?,
        0x82 => {
            let (length, rest) = rest.split_first_chunk()?;
            (u16::from_be_bytes(*length).into(), rest)
        }
        _ => return None,
    };
    rest.split_at_checked(length).filter(|_| found == kind)
}
