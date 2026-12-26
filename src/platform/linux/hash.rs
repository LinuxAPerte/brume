//! Fingerprints of files.

use std::io::{self, Read};

use gtk::glib;

/// SHA-256 in lower case hexadecimal.
pub fn sha256(mut content: impl Read) -> io::Result<String> {
    let unusable = || io::Error::other("SHA-256 is not available");
    let mut sum = glib::Checksum::new(glib::ChecksumType::Sha256).ok_or_else(unusable)?;
    let mut buffer = vec![0; 64 * 1024];
    loop {
        match content.read(&mut buffer)? {
            0 => return sum.string().ok_or_else(unusable),
            length => sum.update(&buffer[..length]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_a_published_value() {
        assert_eq!(
            sha256(&b"abc"[..]).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
