//! Data that only the current user of Windows can read. It is encrypted with AES-256-GCM and a key made
//! for this one time, and Windows protects the key (DPAPI).

use std::{ffi::c_void, io, ptr};

use windows::Win32::{
    Foundation::{HLOCAL, LocalFree},
    Security::Cryptography::{
        BCRYPT_AES_GCM_ALG_HANDLE, BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO, BCRYPT_FLAGS,
        BCRYPT_KEY_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptDecrypt, BCryptDestroyKey,
        BCryptEncrypt, BCryptGenRandom, BCryptGenerateSymmetricKey, CRYPT_INTEGER_BLOB,
        CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};
use windows_core::PCWSTR;

use crate::platform::secret::Secret;

/// Version of the format: header, length of the protected key, protected key, nonce, tag, data.
const HEADER: &[u8] = b"BRUME1";
const KEY: usize = 32;
const NONCE: usize = 12;
const TAG: usize = 16;

/// Encrypts `data`. Only [`open`] with the same `purpose` gives it back.
pub fn seal(data: &[u8], purpose: &str) -> io::Result<Vec<u8>> {
    let mut key = Secret::new(vec![0; KEY]);
    let mut nonce = [0; NONCE];
    fill_with_chance(key.bytes_mut())?;
    fill_with_chance(&mut nonce)?;
    let protected = protect(key.bytes(), purpose)?;
    let context = context(&protected, purpose);
    let mut tag = [0; TAG];
    let mut encrypted = vec![0; data.len()];
    Key::new(key.bytes())?.encrypt(data, &mut nonce, &mut tag, &context, &mut encrypted)?;

    let mut sealed = HEADER.to_vec();
    sealed.extend((protected.len() as u32).to_le_bytes());
    for part in [&protected[..], &nonce, &tag, &encrypted] {
        sealed.extend(part);
    }
    Ok(sealed)
}

/// Fails if anything was changed, for another user and on another computer.
pub fn open(sealed: &[u8], purpose: &str) -> io::Result<Secret> {
    let damaged = || io::Error::from(io::ErrorKind::InvalidData);
    let rest = sealed.strip_prefix(HEADER).ok_or_else(damaged)?;
    let (length, rest) = rest.split_first_chunk().ok_or_else(damaged)?;
    let length = u32::from_le_bytes(*length) as usize;
    let (protected, rest) = rest.split_at_checked(length).ok_or_else(damaged)?;
    let (nonce, rest) = rest.split_first_chunk::<NONCE>().ok_or_else(damaged)?;
    let (tag, encrypted) = rest.split_first_chunk::<TAG>().ok_or_else(damaged)?;
    let key = unprotect(protected, purpose)?;
    if key.bytes().len() != KEY {
        return Err(damaged());
    }
    let mut data = Secret::new(vec![0; encrypted.len()]);
    Key::new(key.bytes())?.decrypt(
        encrypted,
        &mut nonce.clone(),
        &mut tag.clone(),
        &context(protected, purpose),
        data.bytes_mut(),
    )?;
    Ok(data)
}

fn fill_with_chance(bytes: &mut [u8]) -> io::Result<()> {
    // SAFETY: the function only writes in the slice.
    Ok(unsafe { BCryptGenRandom(None, bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok()?)
}

/// A key of AES-256.
struct Key(BCRYPT_KEY_HANDLE);

impl Key {
    fn new(key: &[u8]) -> io::Result<Self> {
        let mut handle = BCRYPT_KEY_HANDLE::default();
        // SAFETY: Windows allocates the object of the key itself when it is given none.
        unsafe { BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut handle, None, key, 0) }
            .ok()?;
        Ok(Self(handle))
    }

    fn encrypt(
        &self,
        data: &[u8],
        nonce: &mut [u8; NONCE],
        tag: &mut [u8; TAG],
        context: &[u8],
        encrypted: &mut [u8],
    ) -> io::Result<()> {
        let mode = mode(nonce, tag, context);
        let mut written = 0;
        // SAFETY: `mode` points to data that outlives the call, and both buffers have the same length.
        unsafe {
            BCryptEncrypt(
                self.0,
                Some(data),
                Some(ptr::from_ref(&mode).cast()),
                None,
                Some(encrypted),
                &mut written,
                BCRYPT_FLAGS(0),
            )
        }
        .ok()?;
        Ok(())
    }

    fn decrypt(
        &self,
        encrypted: &[u8],
        nonce: &mut [u8; NONCE],
        tag: &mut [u8; TAG],
        context: &[u8],
        data: &mut [u8],
    ) -> io::Result<()> {
        let mode = mode(nonce, tag, context);
        let mut written = 0;
        // SAFETY: as above. The call fails when the tag is not the right one.
        unsafe {
            BCryptDecrypt(
                self.0,
                Some(encrypted),
                Some(ptr::from_ref(&mode).cast()),
                None,
                Some(data),
                &mut written,
                BCRYPT_FLAGS(0),
            )
        }
        .ok()?;
        Ok(())
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the handle is destroyed once.
        let _ = unsafe { BCryptDestroyKey(self.0) };
    }
}

/// What is not secret, but cannot be changed either.
fn context(protected: &[u8], purpose: &str) -> Vec<u8> {
    [HEADER, purpose.as_bytes(), protected].concat()
}

fn mode(
    nonce: &mut [u8; NONCE],
    tag: &mut [u8; TAG],
    context: &[u8],
) -> BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
    BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
        cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
        dwInfoVersion: 1,
        pbNonce: nonce.as_mut_ptr(),
        cbNonce: NONCE as u32,
        // Only read, in spite of its type.
        pbAuthData: context.as_ptr().cast_mut(),
        cbAuthData: context.len() as u32,
        pbTag: tag.as_mut_ptr(),
        cbTag: TAG as u32,
        ..Default::default()
    }
}

fn protect(key: &[u8], purpose: &str) -> io::Result<Vec<u8>> {
    let mut protected = CRYPT_INTEGER_BLOB::default();
    // SAFETY: the inputs outlive the call, which allocates the output.
    unsafe {
        CryptProtectData(
            &blob(key),
            PCWSTR::null(),
            Some(&blob(purpose.as_bytes())),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut protected,
        )
    }?;
    Ok(take(protected).bytes().to_vec())
}

fn unprotect(protected: &[u8], purpose: &str) -> io::Result<Secret> {
    let mut key = CRYPT_INTEGER_BLOB::default();
    // SAFETY: as above.
    unsafe {
        CryptUnprotectData(
            &blob(protected),
            None,
            Some(&blob(purpose.as_bytes())),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut key,
        )
    }?;
    Ok(take(key))
}

fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        // Only read, in spite of its type.
        pbData: bytes.as_ptr().cast_mut(),
    }
}

/// Copies what Windows allocated, wipes it and frees it.
fn take(blob: CRYPT_INTEGER_BLOB) -> Secret {
    // SAFETY: Windows gave this memory and its length, and nothing else uses it.
    unsafe {
        let bytes = std::slice::from_raw_parts_mut(blob.pbData, blob.cbData as usize);
        let copy = Secret::new(bytes.to_vec());
        crate::platform::secret::wipe(bytes);
        LocalFree(Some(HLOCAL(blob.pbData.cast::<c_void>())));
        copy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_back_what_was_sealed_and_never_in_clear() {
        for data in [&b""[..], b"correct horse battery staple", &[7; 100_000]] {
            let sealed = seal(data, "test").unwrap();
            assert_eq!(open(&sealed, "test").unwrap().bytes(), data);
            assert!(data.is_empty() || !sealed.windows(data.len()).any(|part| part == data));
            // A new key and a new nonce each time.
            assert_ne!(sealed, seal(data, "test").unwrap());
        }
    }

    #[test]
    fn refuses_what_was_changed() {
        let sealed = seal(b"secret", "vault").unwrap();
        assert!(open(&sealed, "history").is_err());
        for index in 0..sealed.len() {
            let mut changed = sealed.clone();
            changed[index] ^= 1;
            assert!(open(&changed, "vault").is_err(), "byte {index}");
        }
        for length in 0..sealed.len() {
            assert!(open(&sealed[..length], "vault").is_err());
        }
    }
}
