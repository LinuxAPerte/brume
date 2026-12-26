//! Conversions between Rust strings and the UTF-16 strings of Windows.

use windows::core::PWSTR;

/// UTF-16 text ending with a zero, as Win32 functions expect it.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Reads a string allocated by a COM call, and frees it.
pub fn take(text: PWSTR) -> String {
    webview2_com::take_pwstr(text)
}
