//! Network folders. The system opens them itself, beside the proxy of the Mullvad mode.

/// Tells whether an address leads to a file of another computer.
pub fn is_share(address: &str) -> bool {
    address.starts_with("file://") && !address.starts_with("file:///")
}
