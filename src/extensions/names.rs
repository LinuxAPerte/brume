//! The names that an archive gives to its files, for a folder of Windows.

use std::collections::{HashMap, hash_map::Entry};

/// The extensions tried have at most four folders inside each other and names of 77 characters. Many programs of Windows
/// stop at 260 with the folder of the profile.
const DEEPEST: usize = 16;
const LONGEST: usize = 150;

#[derive(Default)]
pub struct Names {
    /// In capitals: the name as it was written, and whether it is a folder.
    seen: HashMap<String, (String, bool)>,
}

impl Names {
    /// Tells whether a name stays in the folder and has a place of its own there. A folder ends with `/`.
    pub fn accept(&mut self, name: &str) -> bool {
        let path = name.strip_suffix('/').unwrap_or(name);
        path.chars().count() <= LONGEST
            && path.split('/').count() <= DEEPEST
            && path.split('/').all(is_allowed)
            && path
                .match_indices('/')
                .all(|(end, _)| self.has_place(&path[..end], true))
            && self.has_place(path, name.ends_with('/'))
    }

    fn has_place(&mut self, path: &str, is_folder: bool) -> bool {
        match self.seen.entry(path.to_uppercase()) {
            Entry::Vacant(place) => {
                place.insert((path.to_owned(), is_folder));
                true
            }
            Entry::Occupied(place) => is_folder && *place.get() == (path.to_owned(), true),
        }
    }
}

fn is_allowed(part: &str) -> bool {
    let is_forbidden = |it: char| it.is_control() || r#"\:*?"<>|"#.contains(it);
    !part.is_empty()
        && !part.ends_with(['.', ' '])
        && !part.contains(is_forbidden)
        && !is_device(part)
}

/// Windows opens a device instead of a file, whatever follows the first dot.
fn is_device(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or_default().trim_end();
    let stem = stem.to_ascii_uppercase();
    let is_port = |name: &str| {
        let mut number = name.chars();
        matches!(number.next(), Some('0'..='9' | '¹' | '²' | '³')) && number.next().is_none()
    };
    ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$", "CLOCK$"].contains(&stem.as_str())
        || ["COM", "LPT"]
            .iter()
            .any(|port| stem.strip_prefix(port).is_some_and(is_port))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accepts(names: &[&str]) -> bool {
        let mut seen = Names::default();
        names.iter().all(|name| seen.accept(name))
    }

    #[test]
    fn ordinary_names_are_accepted() {
        for names in [
            &["manifest.json", "_locales/", "_locales/fr/messages.json"][..],
            &["a/b.js", "a/", "a/c.js", "a/b/"],
            &[
                "été/日本.png",
                ".hidden",
                "a b/c..d.js",
                "console.js",
                "com10",
                "nul-1",
            ],
            &["ß", "s"],
        ] {
            assert!(accepts(names), "{names:?}");
        }
        assert!(accepts(&[&"a/".repeat(DEEPEST - 1), &"é".repeat(LONGEST)]));
    }

    #[test]
    fn a_name_that_leaves_the_folder_or_that_windows_changes_is_refused() {
        for name in [
            "",
            "/",
            "//",
            "/a",
            "a//b",
            "..",
            "../a",
            "a/../b",
            "a/..",
            ".",
            "./a",
            "a/./b",
            "...",
            "C:/a",
            "C:a",
            "a:b",
            "a.js::$DATA",
            "\\\\server\\a",
            "..\\a",
            "a\\b",
            "\\a",
            "a.",
            "a ",
            "a./b",
            "a /b",
            "a.js .",
            "a\0",
            "a\nb",
            "a\u{85}",
            "a?",
            "a*",
            "a|b",
            "<a>",
            "\"",
            "nul",
            "NUL",
            "nul.txt",
            "a/Aux.js",
            "con .txt",
            "COM1",
            "com¹.js",
            "lpt9.a.b",
            "conin$",
        ] {
            assert!(!accepts(&[name]), "{name:?}");
        }
        assert!(!accepts(&[&"a/".repeat(DEEPEST + 1)]));
        assert!(!accepts(&[&"é".repeat(LONGEST + 1)]));
    }

    #[test]
    fn two_names_for_the_same_place_are_refused() {
        for names in [
            ["a.js", "a.js"],
            ["a.js", "A.js"],
            ["É/a", "é/b"],
            ["a/b.js", "A/c.js"],
            ["a", "a/b"],
            ["a/b", "a"],
            ["a", "a/"],
            ["a/", "A/"],
        ] {
            assert!(!accepts(&names), "{names:?}");
        }
    }
}
