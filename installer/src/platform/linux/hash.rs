//! SHA-256, computed by GLib.

use std::io;

use gtk::glib;

pub fn sha256(content: &[u8]) -> io::Result<[u8; 32]> {
    let unusable = || io::Error::other("SHA-256 is not available");
    let mut sum = glib::Checksum::new(glib::ChecksumType::Sha256).ok_or_else(unusable)?;
    sum.update(content);
    sum.digest().try_into().map_err(|_| unusable())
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
