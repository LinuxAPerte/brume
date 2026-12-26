//! SHA-256, computed by Windows.

use windows::{
    Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash},
    core::Result,
};

/// `content` must be shorter than 4 GB.
pub fn sha256(content: &[u8]) -> Result<[u8; 32]> {
    let mut hash = [0; 32];
    // SAFETY: the lengths come from the slices, and the algorithm is a constant that is always valid.
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, content, &mut hash) }.ok()?;
    Ok(hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_value() {
        // From FIPS 180-2, for "abc".
        let hash = sha256(b"abc").unwrap();
        assert_eq!(hash[..4], [0xba, 0x78, 0x16, 0xbf]);
        assert_eq!(hash[28..], [0xf2, 0x00, 0x15, 0xad]);
    }
}
