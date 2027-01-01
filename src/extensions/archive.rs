//! A ZIP file opened with care. The one of an extension comes from a stranger: it is checked as a whole before anything is
//! read or written, and the smallest doubt refuses it.

#[cfg(test)]
mod tests;

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read, Write},
    ops::Range,
    path::Path,
};

use flate2::{CrcWriter, bufread::DeflateDecoder};

use super::{names::Names, package::Refusal};

/// The largest extension tried has 121 MB once opened, 1,039 files, and grows 4 times.
const LARGEST_OPENED: usize = 600_000_000;
const MOST_FILES: usize = 10_000;
const MOST_GROWTH: usize = 50;
/// Below that size, the growth has no importance.
const SMALL: usize = 10_000_000;

/// The end of the directory, without its comment.
const END: usize = 22;
const LONGEST_COMMENT: usize = 0xffff;

/// Sizes after the content, name in UTF-8, and two bits that tell how hard the compressor worked.
const KNOWN_FLAGS: usize = 0x0808 | 0x0006;
const SIZES_AFTER: usize = 0x0008;

pub struct Archive {
    bytes: Vec<u8>,
    files: BTreeMap<String, Content>,
    names: Names,
}

enum Content {
    Packed(Entry),
    /// Written by Brume.
    Ours(Vec<u8>),
}

struct Entry {
    /// Its bytes in the archive.
    data: Range<usize>,
    is_deflated: bool,
    size: usize,
    crc: u32,
}

impl Archive {
    /// The archive that starts there in the file.
    pub fn open(bytes: Vec<u8>, start: usize) -> Result<Self, Refusal> {
        let zip = bytes.get(start..).ok_or(Refusal::Damaged)?;
        let mut files = BTreeMap::new();
        let mut names = Names::default();
        let mut places = Vec::new();
        for (name, place, mut entry) in directory(zip)? {
            if !names.accept(name) {
                return Err(Refusal::Unsafe);
            }
            places.push(place);
            if !name.ends_with('/') {
                entry.data = start + entry.data.start..start + entry.data.end;
                files.insert(name.to_owned(), entry);
            } else if entry.size > 0 {
                return Err(Refusal::Damaged);
            }
        }
        places.sort_unstable_by_key(|place| place.start);
        if places.windows(2).any(|two| two[0].end > two[1].start) {
            return Err(Refusal::Damaged);
        }
        let opened: usize = files.values().map(|entry| entry.size).sum();
        if opened > LARGEST_OPENED || opened > SMALL.max(MOST_GROWTH * zip.len()) {
            return Err(Refusal::TooBig);
        }
        for entry in files.values() {
            pour(&bytes, entry, io::sink()).map_err(|_| Refusal::Damaged)?;
        }
        let files = files.into_iter();
        let files = files.map(|(name, entry)| (name, Content::Packed(entry)));
        Ok(Self {
            files: files.collect(),
            bytes,
            names,
        })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    /// Takes a folder out, whatever its case.
    pub fn remove(&mut self, folder: &str) {
        self.files.retain(|name, _| {
            let first = name.split('/').next().unwrap_or_default();
            !first.eq_ignore_ascii_case(folder)
        });
    }

    /// The content of a file, unless it is longer than that.
    pub fn read(&self, name: &str, longest: usize) -> Option<Vec<u8>> {
        match self.files.get(name)? {
            Content::Packed(entry) if entry.size <= longest => {
                let mut content = Vec::with_capacity(entry.size);
                pour(&self.bytes, entry, &mut content).ok()?;
                Some(content)
            }
            Content::Ours(content) if content.len() <= longest => Some(content.clone()),
            _ => None,
        }
    }

    /// Changes a file, or adds one with a name that is safe and free.
    pub fn put(&mut self, name: &str, content: Vec<u8>) -> Result<(), Refusal> {
        let is_known = self.files.contains_key(name);
        if !is_known && (name.ends_with('/') || !self.names.accept(name)) {
            return Err(Refusal::Unsafe);
        }
        self.files.insert(name.to_owned(), Content::Ours(content));
        Ok(())
    }

    /// Writes the files in a folder that exists and is empty, except this one.
    pub fn write(&self, folder: &Path, except: &str) -> io::Result<()> {
        for (name, content) in self.files.iter().filter(|(name, _)| *name != except) {
            let path = folder.join(name);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut file = File::create_new(path)?;
            match content {
                Content::Packed(entry) => pour(&self.bytes, entry, file)?,
                Content::Ours(content) => file.write_all(content)?,
            }
        }
        Ok(())
    }
}

/// Fails when the content is not the one that the directory tells.
fn pour(archive: &[u8], entry: &Entry, to: impl Write) -> io::Result<()> {
    let data = &archive[entry.data.clone()];
    let mut to = CrcWriter::new(to);
    // One byte more than expected is enough to know that there are too many.
    let most = entry.size as u64 + 1;
    let read = if entry.is_deflated {
        let mut inflated = DeflateDecoder::new(data);
        io::copy(&mut inflated.by_ref().take(most), &mut to)?;
        inflated.total_in()
    } else {
        io::copy(&mut data.take(most), &mut to)?
    };
    let is_whole = read == data.len() as u64
        && to.crc().amount() as usize == entry.size
        && to.crc().sum() == entry.crc;
    if !is_whole {
        return Err(io::ErrorKind::InvalidData.into());
    }
    to.flush()
}

type Found<'a> = (&'a str, Range<usize>, Entry);

/// The entries that the end of the file announces: their name, all the room that they take, and where their content is.
fn directory(zip: &[u8]) -> Result<Vec<Found<'_>>, Refusal> {
    let last = zip.len().checked_sub(END).ok_or(Refusal::Damaged)?;
    let mut ends = (last.saturating_sub(LONGEST_COMMENT)..=last).rev();
    let end = ends
        .find(|&at| zip[at..].starts_with(b"PK\x05\x06") && u16_at(zip, at + 20) == Some(last - at))
        .ok_or(Refusal::Damaged)?;
    let field = |at| u16_at(zip, end + at).ok_or(Refusal::Damaged);
    let count = field(10)?;
    if count > MOST_FILES {
        return Err(Refusal::TooBig);
    }
    // Everything is in one file, and the directory is just before its end. This also refuses the 64-bit archives.
    let is_alone = field(4)? == 0 && field(6)? == 0 && field(8)? == count;
    let start = u32_at(zip, end + 16).ok_or(Refusal::Damaged)?;
    if !is_alone || u32_at(zip, end + 12) != end.checked_sub(start) {
        return Err(Refusal::Damaged);
    }
    let mut left = &zip[start..end];
    let mut found = Vec::new();
    for _ in 0..count {
        found.push(entry(&zip[..start], &mut left)?);
    }
    match left {
        [] => Ok(found),
        _ => Err(Refusal::Damaged),
    }
}

/// The next entry of the directory. The content must be told in the same way in front of itself.
fn entry<'a>(contents: &[u8], directory: &mut &'a [u8]) -> Result<Found<'a>, Refusal> {
    // The kind of file, that Unix writes there: none, a folder or an ordinary file. The others are links and devices.
    if u32_at(directory, 38).is_some_and(|it| !matches!(it >> 28, 0 | 4 | 8)) {
        return Err(Refusal::Unsafe);
    }
    let read = |directory: &'a [u8]| {
        let small = |at| u16_at(directory, at);
        let large = |at| u32_at(directory, at);
        let name = directory.get(46..46 + small(28)?)?;
        let next = directory.get(46 + name.len() + small(30)? + small(32)?..)?;
        let (flags, method) = (small(8)?, small(10)?);
        let (packed, size) = (large(20)?, large(24)?);
        let is_known = flags & !KNOWN_FLAGS == 0 && matches!(method, 0 | 8);
        if !directory.starts_with(b"PK\x01\x02") || !is_known {
            return None;
        }

        let start = large(42)?;
        let local = contents.get(start..)?;
        let data = start + 30 + u16_at(local, 26)? + u16_at(local, 28)?;
        let sizes = |at| {
            Some((
                u32_at(local, at)?,
                u32_at(local, at + 4)?,
                u32_at(local, at + 8)?,
            ))
        };
        let told = (large(16)?, packed, size);
        let is_same = local.starts_with(b"PK\x03\x04")
            && u16_at(local, 6) == Some(flags)
            && u16_at(local, 8) == Some(method)
            && u16_at(local, 26) == Some(name.len())
            && local.get(30..30 + name.len()) == Some(name)
            && (sizes(14)? == told || flags & SIZES_AFTER != 0 && sizes(14)? == (0, 0, 0));
        contents.get(data..data + packed)?;
        let entry = Entry {
            data: data..data + packed,
            is_deflated: method == 8,
            size,
            crc: told.0 as u32,
        };
        let name = str::from_utf8(name).ok()?;
        is_same.then_some((next, (name, start..data + packed, entry)))
    };
    let (next, found) = read(directory).ok_or(Refusal::Damaged)?;
    *directory = next;
    Ok(found)
}

fn u16_at(bytes: &[u8], at: usize) -> Option<usize> {
    let bytes = bytes.get(at..)?.first_chunk()?;
    Some(u16::from_le_bytes(*bytes).into())
}

fn u32_at(bytes: &[u8], at: usize) -> Option<usize> {
    let bytes = bytes.get(at..)?.first_chunk()?;
    Some(u32::from_le_bytes(*bytes) as usize)
}
