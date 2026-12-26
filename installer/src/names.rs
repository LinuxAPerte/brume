//! Names of the installed files. They come from the content of the installer and from a list on the
//! disk: neither may lead out of the folder of Brume.

/// Longest name, with its folders. It leaves room for the folder of the user.
const MAX_LENGTH: usize = 120;

/// Names that Windows gives to devices, whatever their extension is.
const DEVICES: &[&str] = &["con", "prn", "aux", "nul"];

/// Accepts only names such as `licenses/rust-crates.txt`: with so few characters, there is no other
/// disk, no parent folder, no hidden stream and no character that looks like another one.
pub fn is_safe(name: &str) -> bool {
    name.len() <= MAX_LENGTH && name.split('/').all(is_safe_part)
}

fn is_safe_part(part: &str) -> bool {
    !part.is_empty()
        && part
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
        && !part.starts_with('.')
        // Windows forgets the last dot: two names would then be the same file.
        && !part.ends_with('.')
        && !is_device(part)
}

fn is_device(part: &str) -> bool {
    let name = part.split('.').next().unwrap_or_default();
    let name = name.to_ascii_lowercase();
    let is_port = ["com", "lpt"].iter().any(|port| {
        name.strip_prefix(port)
            .is_some_and(|number| number.len() == 1 && number.as_bytes()[0].is_ascii_digit())
    });
    is_port || DEVICES.contains(&name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_of_brume_are_accepted() {
        for name in [
            "brume.exe",
            "LICENSE",
            "README.fr.md",
            "licenses/rust-crates.txt",
            "console.txt",
            "com10",
        ] {
            assert!(is_safe(name), "{name}");
        }
    }

    #[test]
    fn hostile_names_are_refused() {
        for name in [
            "",
            "/",
            "/brume.exe",
            "\\brume.exe",
            "..",
            "../brume.exe",
            "licenses/../../brume.exe",
            "licenses//a",
            "licenses/",
            "licenses\\a",
            "..\\a",
            "C:a",
            "C:\\a",
            "C:/a",
            "\\\\server\\share\\a",
            "//server/share/a",
            "a:stream",
            "a.",
            "a ",
            " a",
            ".new",
            "NUL",
            "nul.txt",
            "Con",
            "licenses/com1.txt",
            "LPT9",
            "a\0b",
            "a\nb",
            "a\u{202e}txt.exe",
            "é",
            "a*",
            "a\"b",
        ] {
            assert!(!is_safe(name), "{name:?}");
        }
        assert!(!is_safe(&"a".repeat(MAX_LENGTH + 1)));
    }
}
