//! The most that Brume takes from a file written by another program. A small file can name the same long text
//! thousands of times: without these limits, it would fill the memory.

use std::io;

/// Bytes of an address, or of all the texts of a cookie. What is longer is left out: once cut, it would be
/// another one.
pub const ADDRESS: usize = 8192;
/// Bytes of a title or of the name of a folder. What is longer is cut.
const NAME: usize = 500;
/// Bytes of the path of a folder, which every bookmark repeats.
const FOLDER: usize = 1000;
/// Bytes of everything that one file gives, once in memory. Half a million of ordinary bookmarks fit.
const TOTAL: usize = 128 << 20;

/// The start of a title that is too long.
pub fn name(text: &str) -> &str {
    &text[..text.floor_char_boundary(NAME)]
}

/// Path of a folder inside of another one. The separator is not accepted in a name. A folder that is too deep
/// gives what it holds to the one above.
pub fn subfolder(parent: &str, name: &str) -> String {
    let name = self::name(name.trim()).trim_end().replace('/', "-");
    if name.is_empty() || parent.len() + 1 + name.len() > FOLDER {
        parent.to_owned()
    } else if parent.is_empty() {
        name
    } else {
        format!("{parent}/{name}")
    }
}

/// What can still be taken from a file.
pub struct Budget(usize);

impl Default for Budget {
    fn default() -> Self {
        Self(TOTAL)
    }
}

impl Budget {
    /// Gives this item back, unless there are too many of them. `texts` are the sizes of what it holds, counted
    /// each time that they are copied.
    pub fn keep<T>(&mut self, item: T, texts: &[usize]) -> io::Result<T> {
        let size = texts.iter().sum::<usize>() + size_of::<T>();
        self.0 = (self.0.checked_sub(size))
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "too much data"))?;
        Ok(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_are_cut_between_two_letters() {
        assert_eq!(name("short"), "short");
        assert_eq!(name(&"é".repeat(400)), "é".repeat(NAME / 2));
        assert_eq!(name(&format!("x{}", "é".repeat(400))).len(), NAME - 1);
    }

    #[test]
    fn the_path_of_a_folder_stays_short() {
        assert_eq!(subfolder("", " a/b "), "a-b");
        assert_eq!(subfolder("a", "b"), "a/b");
        assert_eq!(subfolder("a", " "), "a");
        let deep = (0..50).fold(String::new(), |parent, _| {
            subfolder(&parent, &"x".repeat(300))
        });
        assert_eq!(deep.len(), 3 * 300 + 2);
    }

    #[test]
    fn a_file_cannot_give_without_end() {
        let mut budget = Budget::default();
        let taken = (0..).take_while(|_| budget.keep(0u64, &[ADDRESS]).is_ok());
        assert_eq!(taken.count(), TOTAL / (ADDRESS + 8));
    }
}
