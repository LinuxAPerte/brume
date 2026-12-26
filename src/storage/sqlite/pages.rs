//! The pages of a database, with the last changes.

use std::{
    ffi::OsString,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

use super::{
    MAGIC, damaged, is_page_size,
    recovery::{self, Changes},
    u16_at, u32_at,
};

pub struct Pages {
    main: File,
    /// The last ones win.
    changes: Vec<Changes>,
    page_size: usize,
    /// Bytes of each page that hold data.
    pub usable: usize,
    count: u32,
}

impl Pages {
    pub fn open(path: &Path) -> io::Result<Self> {
        let main = File::open(path)?;
        let length = main.metadata()?.len();
        if length == 0 {
            return Err(damaged("empty file"));
        }
        let companion = |end: &str| {
            let mut name = OsString::from(path);
            name.push(end);
            name
        };
        let journal = recovery::read_journal(companion("-journal").as_ref())?;
        let log = recovery::read_log(companion("-wal").as_ref())?;
        let changes: Vec<_> = journal.into_iter().chain(log).collect();

        let mut header = [0; 100];
        let first = changes
            .iter()
            .rev()
            .find_map(|changes| Some((&changes.file, *changes.pages.get(&1)?)));
        read_at(first.unwrap_or((&main, 0)), &mut header)?;
        // The text is always UTF-8 in the browsers.
        if header[..16] != *MAGIC
            || header[19] > 2
            || header[21..24] != [64, 32, 32]
            || u32_at(&header, 56)? != 1
        {
            return Err(damaged("not a database"));
        }
        let page_size = match u16_at(&header, 16)? {
            1 => 65536,
            size => size,
        };
        let usable = page_size.saturating_sub(header[20].into());
        if !is_page_size(page_size)
            || usable < 480
            || changes.iter().any(|changes| changes.page_size != page_size)
        {
            return Err(damaged("wrong size of page"));
        }
        let on_disk = u32::try_from(length / page_size as u64).unwrap_or(u32::MAX);
        let on_disk = changes.last().map_or(on_disk, |changes| changes.count);
        let count = match u32_at(&header, 28)? {
            0 => on_disk,
            _ if header[24..28] != header[92..96] => on_disk,
            count if count > on_disk => return Err(damaged("cut file")),
            count => count,
        };
        Ok(Self {
            main,
            changes,
            page_size,
            usable,
            count,
        })
    }

    /// The part of a page that holds data.
    pub fn read(&self, number: u32) -> io::Result<Vec<u8>> {
        if number == 0 || number > self.count {
            return Err(damaged("page out of the file"));
        }
        let changed = self
            .changes
            .iter()
            .rev()
            .find_map(|changes| Some((&changes.file, *changes.pages.get(&number)?)));
        let start = u64::from(number - 1) * self.page_size as u64;
        let mut page = vec![0; self.usable];
        read_at(changed.unwrap_or((&self.main, start)), &mut page)?;
        Ok(page)
    }
}

fn read_at((mut file, at): (&File, u64), into: &mut [u8]) -> io::Result<()> {
    file.seek(SeekFrom::Start(at))?;
    file.read_exact(into)
}
