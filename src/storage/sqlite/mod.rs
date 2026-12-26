//! Reads and writes the files of SQLite, without SQLite. Only what Brume needs: every line of a table,
//! and a new file made from lines. No request is run, so nothing in a file can ask for anything.
//!
//! The format is described on <https://www.sqlite.org/fileformat2.html>. The tests compare this code with the
//! real SQLite.

#[cfg(test)]
pub mod attack;
mod pages;
mod record;
mod recovery;
mod schema;
mod table;
#[cfg(test)]
mod tests;
mod write;

use std::io;

pub use record::Value;
pub use table::Database;
pub use write::{Index, NewTable, build};

const MAGIC: &[u8; 16] = b"SQLite format 3\0";
/// The first page starts with the header of the file.
const HEADER: usize = 100;

fn damaged(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

fn u16_at(bytes: &[u8], at: usize) -> io::Result<usize> {
    let end = at.checked_add(2).ok_or_else(|| damaged("too far"))?;
    let bytes = bytes.get(at..end).ok_or_else(|| damaged("too short"))?;
    Ok(usize::from(bytes[0]) << 8 | usize::from(bytes[1]))
}

fn u32_at(bytes: &[u8], at: usize) -> io::Result<u32> {
    let end = at.checked_add(4).ok_or_else(|| damaged("too far"))?;
    let bytes = bytes.get(at..end).ok_or_else(|| damaged("too short"))?;
    Ok(bytes
        .iter()
        .fold(0, |all, byte| all << 8 | u32::from(*byte)))
}

/// Pages have a power of two as size.
fn is_page_size(size: usize) -> bool {
    size.is_power_of_two() && (512..=65536).contains(&size)
}

/// Bytes of a content that stay in the page of its line, and not in the pages that follow it.
fn local_size(length: usize, usable: usize, is_table: bool) -> usize {
    let most = if is_table {
        usable - 35
    } else {
        (usable - 12) * 64 / 255 - 23
    };
    if length <= most {
        return length;
    }
    let least = (usable - 12) * 32 / 255 - 23;
    let wanted = least + (length - least) % (usable - 4);
    if wanted <= most { wanted } else { least }
}
