//! The files that `scripts/package.ps1` appends to this program to make the installer.
//!
//! Numbers are little-endian. The end of the installer is:
//!
//! | Size | Content |
//! | --- | --- |
//! | | This program |
//! | 2, then as given | Version of Brume |
//! | 4 | Number of files |
//! | 2, then as given | For each file: its name |
//! | 8, then as given | For each file: its content |
//! | 8 | Size of everything since the version |
//! | 4 | Version of this format |
//! | 8 | `BRUMESET` |
//! | 32 | SHA-256 of everything before |

use crate::{installed, names, platform::hash::sha256};

const MARK: &[u8; 8] = b"BRUMESET";
const FORMAT: u32 = 1;
const HASH_LENGTH: usize = 32;
/// Far above the size of Brume, and small enough to be read in memory.
const MAX_LENGTH: usize = 1 << 30;

#[derive(Debug, PartialEq)]
pub struct Package<'a> {
    /// This program without its files, which is the uninstaller.
    pub program: &'a [u8],
    pub version: &'a str,
    pub files: Vec<File<'a>>,
}

#[derive(Debug, PartialEq)]
pub struct File<'a> {
    pub name: &'a str,
    pub content: &'a [u8],
}

/// Checks and reads an installer. Gives nothing if it is not one, or if any byte of it is wrong.
pub fn open(installer: &[u8]) -> Option<Package<'_>> {
    if installer.len() > MAX_LENGTH {
        return None;
    }
    let (signed, hash) = installer.split_at_checked(installer.len().checked_sub(HASH_LENGTH)?)?;
    let signed = signed.strip_suffix(MARK)?;
    let (rest, format) = signed.split_last_chunk()?;
    if u32::from_le_bytes(*format) != FORMAT {
        return None;
    }
    let (rest, length) = rest.split_last_chunk()?;
    let length = usize::try_from(u64::from_le_bytes(*length)).ok()?;
    let (program, content) = rest.split_at_checked(rest.len().checked_sub(length)?)?;
    let everything = &installer[..installer.len() - HASH_LENGTH];
    if sha256(everything).ok()? != *hash {
        return None;
    }
    read(program, content)
}

fn read<'a>(program: &'a [u8], content: &'a [u8]) -> Option<Package<'a>> {
    let mut content = Reader(content);
    let version = content.text()?;
    let mut files = Vec::new();
    for _ in 0..u32::from_le_bytes(content.array()?) {
        let name = content.text()?;
        let length = u64::from_le_bytes(content.array()?);
        let content = content.take(length.try_into().ok()?)?;
        files.push(File { name, content });
    }
    let is_valid = content.0.is_empty()
        && is_version(version)
        && files.iter().all(|file| is_accepted(file.name))
        && files.iter().any(|file| file.name == installed::PROGRAM)
        && !has_duplicates(&files);
    is_valid.then_some(Package {
        program,
        version,
        files,
    })
}

fn is_version(text: &str) -> bool {
    (1..=32).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".-+".contains(&byte))
}

fn is_accepted(name: &str) -> bool {
    names::is_safe(name)
        && ![installed::UNINSTALLER, installed::LIST]
            .iter()
            .any(|own| own.eq_ignore_ascii_case(name))
}

/// Windows does not tell capitals from small letters.
fn has_duplicates(files: &[File]) -> bool {
    let mut names: Vec<_> = (files.iter())
        .map(|file| file.name.to_ascii_lowercase())
        .collect();
    names.sort();
    names.windows(2).any(|pair| pair[0] == pair[1])
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(taken)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn text(&mut self) -> Option<&'a str> {
        let length = u16::from_le_bytes(self.array()?);
        std::str::from_utf8(self.take(length.into())?).ok()
    }
}

#[cfg(test)]
mod tests;
