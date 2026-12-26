//! Fingerprint of a file, computed by Windows.

use std::io::{self, Read};

use windows::Win32::Security::Cryptography::{
    BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptCreateHash, BCryptDestroyHash,
    BCryptFinishHash, BCryptHashData,
};

/// SHA-256 in lower case hexadecimal.
pub fn sha256(mut content: impl Read) -> io::Result<String> {
    let hash = Hash::new()?;
    let mut buffer = vec![0; 1 << 16];
    loop {
        let read = content.read(&mut buffer)?;
        if read == 0 {
            return hash.finish();
        }
        hash.add(&buffer[..read])?;
    }
}

struct Hash(BCRYPT_HASH_HANDLE);

impl Hash {
    fn new() -> io::Result<Self> {
        let mut handle = BCRYPT_HASH_HANDLE::default();
        // SAFETY: Windows allocates the object of the hash itself when it is given none.
        unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut handle, None, None, 0) }.ok()?;
        Ok(Self(handle))
    }

    fn add(&self, data: &[u8]) -> io::Result<()> {
        // SAFETY: the handle is live and `data` is only read.
        Ok(unsafe { BCryptHashData(self.0, data, 0) }.ok()?)
    }

    fn finish(self) -> io::Result<String> {
        let mut digest = [0; 32];
        // SAFETY: the buffer has the length of a SHA-256.
        unsafe { BCryptFinishHash(self.0, &mut digest, 0) }.ok()?;
        Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

impl Drop for Hash {
    fn drop(&mut self) {
        // SAFETY: the handle is live and used no more.
        let _ = unsafe { BCryptDestroyHash(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_the_known_fingerprints() {
        let of = |content: &[u8]| sha256(content).unwrap();
        let results = [of(b""), of(b"abc"), of(&vec![b'a'; 1_000_000])];
        let known = [
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0",
        ];
        assert_eq!(results, known);
    }
}
