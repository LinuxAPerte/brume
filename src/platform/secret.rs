//! Data that must not stay in the memory, nor appear in a message.

use std::{fmt, ptr, sync::atomic};

/// Bytes that are wiped once they are no longer needed.
pub struct Secret(Vec<u8>);

impl Secret {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    #[cfg(windows)]
    pub fn bytes_mut(&mut self) -> &mut [u8] {
        &mut self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("(secret)")
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        wipe(&mut self.0);
    }
}

/// Writes zeros that the compiler cannot leave out.
#[allow(unsafe_code)]
pub fn wipe(bytes: &mut [u8]) {
    for byte in bytes {
        // SAFETY: the reference is valid for one byte.
        unsafe { ptr::write_volatile(byte, 0) };
    }
    atomic::compiler_fence(atomic::Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_never_written_in_a_message() {
        let secret = Secret::new(b"password".to_vec());
        assert_eq!(format!("{:?}", Some(&secret)), "Some((secret))");
    }

    #[test]
    fn is_wiped() {
        let mut bytes = *b"password";
        wipe(&mut bytes);
        assert_eq!(bytes, [0; 8]);
    }
}
