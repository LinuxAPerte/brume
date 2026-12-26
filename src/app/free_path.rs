//! A place where a file that arrives replaces nothing.

use std::path::{Path, PathBuf};

/// Adds a number to the name when the file already exists.
pub(super) fn free_path(folder: &Path, name: &str, is_taken: impl Fn(&Path) -> bool) -> PathBuf {
    let first = folder.join(name);
    if !is_taken(&first) {
        return first;
    }
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, format!(".{extension}")),
        _ => (name, String::new()),
    };
    (1..)
        .map(|number| folder.join(format!("{stem} ({number}){extension}")))
        .find(|path| !is_taken(path))
        .unwrap_or(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_overwrites_a_file() {
        let folder = Path::new("C:\\d");
        let taken = [
            folder.join("a.txt"),
            folder.join("a (1).txt"),
            folder.join(".rc"),
        ];
        let free = |name| free_path(folder, name, |path| taken.contains(&path.to_path_buf()));
        assert_eq!(free("b.txt"), folder.join("b.txt"));
        assert_eq!(free("a.txt"), folder.join("a (2).txt"));
        assert_eq!(free(".rc"), folder.join(".rc (1)"));
    }
}
