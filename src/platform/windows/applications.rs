//! Applications that open the addresses a browser does not show, such as `mailto:`.

use windows::{
    Win32::UI::{
        Shell::{
            ASSOCF, ASSOCF_IS_PROTOCOL, ASSOCF_NONE, ASSOCSTR, ASSOCSTR_EXECUTABLE,
            ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW, ShellExecuteW,
        },
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
    core::{HSTRING, PCWSTR, PWSTR, w},
};

/// Longest address given to an application.
const MAX_ADDRESS: usize = 2048;

/// Addresses that read files or run Windows tools: no page may open them.
const REFUSED: &[&str] = &[
    "about",
    "blob",
    "data",
    "disk",
    "disks",
    "file",
    "hcp",
    "ie.http",
    "javascript",
    "mk",
    "ms-cxh",
    "ms-cxh-full",
    "ms-help",
    "ms-msdt",
    "ms-officecmd",
    "nntp",
    "res",
    "search",
    "search-ms",
    "shell",
    "vbscript",
    "view-source",
    "vnd.ms.radio",
];

/// Tells whether an application opens this kind of address.
pub fn exists_for(address: &str) -> bool {
    query(address, ASSOCSTR_FRIENDLYAPPNAME).is_some()
}

/// Name of the application that opens this kind of address, unless Windows asks which one to use.
pub fn name_for(address: &str) -> Option<String> {
    // Applications of the Microsoft Store have a name but no executable.
    let is_choice = query(address, ASSOCSTR_EXECUTABLE)
        .is_some_and(|path| path.to_ascii_lowercase().ends_with("\\openwith.exe"));
    if is_choice {
        return None;
    }
    query(address, ASSOCSTR_FRIENDLYAPPNAME)
}

/// What `links.rs` of the installer writes.
const KIND: &str = "BrumeLink";

/// Tells whether the links of the other programs open in Brume. `None` when Windows does not know this copy.
pub fn is_default_browser() -> Option<bool> {
    let own = std::env::current_exe().and_then(std::fs::canonicalize).ok();
    let opens = |kind, flags| {
        let program = ask(kind, flags, ASSOCSTR_EXECUTABLE);
        program.is_some_and(|path| std::fs::canonicalize(path).ok() == own)
    };
    let is_known = own.is_some() && opens(KIND, ASSOCF_NONE);
    is_known.then(|| opens("https", ASSOCF_IS_PROTOCOL))
}

/// Opens the page of Windows where the person chooses.
pub fn choose_browser() -> bool {
    start("ms-settings:defaultapps?registeredAppUser=Brume")
}

fn query(address: &str, what: ASSOCSTR) -> Option<String> {
    ask(&scheme_of(address)?, ASSOCF_IS_PROTOCOL, what)
}

fn ask(kind: &str, flags: ASSOCF, what: ASSOCSTR) -> Option<String> {
    let mut text = [0u16; 1024];
    let mut length = text.len() as u32;
    // SAFETY: the buffer and its length match, and the name is zero-terminated.
    let result = unsafe {
        AssocQueryStringW(
            flags,
            what,
            &HSTRING::from(kind),
            PCWSTR::null(),
            Some(PWSTR(text.as_mut_ptr())),
            &mut length,
        )
    };
    result.ok().ok()?;
    let end = text.iter().position(|&unit| unit == 0)?;
    let text = String::from_utf16_lossy(&text[..end]);
    (!text.trim().is_empty()).then_some(text)
}

/// Gives an address to its application.
pub fn open(address: &str) -> bool {
    scheme_of(address).is_some() && start(&escape(address))
}

fn start(address: &str) -> bool {
    // SAFETY: both strings are zero-terminated and outlive the call.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(address),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    // Documented: values above 32 mean success.
    result.0 as usize > 32
}

fn scheme_of(address: &str) -> Option<String> {
    let (scheme, _) = address.split_once(':')?;
    let scheme = scheme.to_ascii_lowercase();
    let is_valid = scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        // One letter is a drive.
        && scheme.len() > 1;
    let is_accepted =
        is_valid && address.len() <= MAX_ADDRESS && !REFUSED.contains(&scheme.as_str());
    is_accepted.then_some(scheme)
}

/// Windows puts the address in a command line: a quote or a space must not end the argument.
fn escape(address: &str) -> String {
    let mut escaped = String::with_capacity(address.len());
    for byte in address.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~:/?#[]@!$&'()*+,;=%".contains(&byte) {
            escaped.push(byte.into());
        } else {
            escaped.push_str(&format!("%{byte:02X}"));
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dangerous_addresses_are_refused() {
        for address in [
            "file:///C:/Windows/win.ini",
            "C:\\Windows\\notepad.exe",
            "search-ms:query=a",
            "MS-MSDT:/id",
            "shell:startup",
            "no scheme",
            "a b:c",
            ":x",
        ] {
            assert_eq!(scheme_of(address), None, "{address}");
        }
        assert_eq!(scheme_of(&format!("mailto:{}", "a".repeat(3000))), None);
        assert_eq!(scheme_of("MailTo:a@example.com").as_deref(), Some("mailto"));
    }

    #[test]
    fn windows_names_the_program_of_a_kind_of_file() {
        let program = ask("regfile", ASSOCF_NONE, ASSOCSTR_EXECUTABLE).unwrap();
        assert!(program.to_ascii_lowercase().ends_with(".exe"), "{program}");
        // The tests are never what the installer declared.
        assert_eq!(is_default_browser(), None);
    }

    #[test]
    fn an_address_stays_one_argument() {
        assert_eq!(
            escape("mailto:a@b.c?subject=x\" /run \\é%20"),
            "mailto:a@b.c?subject=x%22%20/run%20%5C%C3%A9%20"
        );
    }

    #[test]
    fn an_unknown_scheme_has_no_application() {
        assert!(!exists_for("brume-unknown-scheme:x"));
    }
}
