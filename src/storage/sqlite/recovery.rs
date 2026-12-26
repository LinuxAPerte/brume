//! What a browser had not put in the main file yet: the log of the last changes (`-wal`), or the pages to put
//! back after a change that did not finish (`-journal`). Nothing is written: the pages are read from there.

use std::{
    collections::HashMap,
    fs::File,
    io::{self, BufReader, Read, Seek, SeekFrom},
    path::Path,
};

use super::{damaged, is_page_size, u32_at};

const JOURNAL_MAGIC: [u8; 8] = [0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7];
const LOG_MAGIC: u32 = 0x377f_0682;
const LOG_VERSION: u32 = 3_007_000;

/// Pages of a companion file that replace the ones of the main file.
pub struct Changes {
    pub file: File,
    /// Where each page starts.
    pub pages: HashMap<u32, u64>,
    pub page_size: usize,
    /// Pages of the database, with these changes.
    pub count: u32,
}

/// Reads whole blocks, and stops without an error at the end of the file.
fn fill(file: &mut impl Read, block: &mut [u8]) -> io::Result<bool> {
    match file.read_exact(block) {
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        result => result.map(|()| true),
    }
}

fn open(path: &Path) -> io::Result<Option<(File, u64)>> {
    match File::open(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        file => {
            let file = file?;
            let length = file.metadata()?.len();
            Ok((length > 0).then_some((file, length)))
        }
    }
}

struct Sum {
    is_big_endian: bool,
    sums: [u32; 2],
}

impl Sum {
    fn add(&mut self, bytes: &[u8]) {
        for pair in bytes.as_chunks::<8>().0 {
            let word = |at: usize| {
                let word = [pair[at], pair[at + 1], pair[at + 2], pair[at + 3]];
                if self.is_big_endian {
                    u32::from_be_bytes(word)
                } else {
                    u32::from_le_bytes(word)
                }
            };
            let [a, b] = self.sums;
            let a = a.wrapping_add(word(0)).wrapping_add(b);
            self.sums = [a, b.wrapping_add(word(4)).wrapping_add(a)];
        }
    }

    fn is(&self, bytes: &[u8], at: usize) -> io::Result<bool> {
        Ok(self.sums == [u32_at(bytes, at)?, u32_at(bytes, at + 4)?])
    }
}

/// Reads the log up to its last finished change. What follows was not finished, or belongs to an older log.
pub fn read_log(path: &Path) -> io::Result<Option<Changes>> {
    let Some((file, _)) = open(path)? else {
        return Ok(None);
    };
    let mut reader = BufReader::with_capacity(1 << 16, &file);
    let mut header = [0; 32];
    if !fill(&mut reader, &mut header)? || u32_at(&header, 0)? & !1 != LOG_MAGIC {
        return Ok(None);
    }
    let page_size = u32_at(&header, 8)? as usize;
    let mut sum = Sum {
        is_big_endian: header[3] & 1 == 1,
        sums: [0; 2],
    };
    sum.add(&header[..24]);
    if !is_page_size(page_size) || !sum.is(&header, 24)? {
        return Ok(None);
    }
    if u32_at(&header, 4)? != LOG_VERSION {
        return Err(damaged("unknown version of the log"));
    }

    let (mut pages, mut waiting, mut count) = (HashMap::new(), Vec::new(), 0);
    let (mut frame, mut page, mut at) = ([0; 24], vec![0; page_size], 32);
    while fill(&mut reader, &mut frame)? && fill(&mut reader, &mut page)? {
        sum.add(&frame[..8]);
        sum.add(&page);
        let number = u32_at(&frame, 0)?;
        if number == 0 || frame[8..16] != header[16..24] || !sum.is(&frame, 16)? {
            break;
        }
        waiting.push((number, at + 24));
        at += 24 + page_size as u64;
        let end = u32_at(&frame, 4)?;
        if end != 0 {
            pages.extend(waiting.drain(..));
            count = end;
        }
    }
    drop(reader);
    Ok((count != 0).then_some(Changes {
        file,
        pages,
        page_size,
        count,
    }))
}

/// Reads the pages as they were before a change that did not finish.
pub fn read_journal(path: &Path) -> io::Result<Option<Changes>> {
    let Some((mut file, length)) = open(path)? else {
        return Ok(None);
    };
    let mut start = [0; 8];
    if !fill(&mut file, &mut start)? || start != JOURNAL_MAGIC {
        return Ok(None);
    }
    // SQLite looks whether that file still exists, to know if the change was finished. Its name comes from the
    // journal: on Windows, a name such as `//unknown.example/x` would go and greet a stranger with the password
    // of the session. So it is never looked for. The browsers do not change several databases at once this way.
    if names_a_group(&mut file, length)? {
        return Err(damaged("change of several databases"));
    }
    let mut found: Option<Changes> = None;
    let (mut at, mut sector) = (0, 512);
    loop {
        file.seek(SeekFrom::Start(at))?;
        let mut header = [0; 28];
        // Nothing more is read for a header: a file could hold only headers.
        if !fill(&mut file, &mut header)? || header[..8] != JOURNAL_MAGIC {
            break;
        }
        // Only the first header says the sizes.
        let (page_size, count) = match &found {
            Some(known) => (known.page_size, known.count),
            None => {
                sector = u64::from(u32_at(&header, 20)?);
                let page_size = u32_at(&header, 24)? as usize;
                if !is_page_size(page_size)
                    || !sector.is_power_of_two()
                    || !(512..=65536).contains(&sector)
                {
                    break;
                }
                (page_size, u32_at(&header, 16)?)
            }
        };
        let start = u32_at(&header, 12)?;
        let record = page_size as u64 + 8;
        let left = length.saturating_sub(at + sector) / record;
        let records = match u32_at(&header, 8)? {
            u32::MAX => left,
            records => u64::from(records).min(left),
        };
        let known = match &mut found {
            Some(known) => known,
            None => found.insert(Changes {
                file: file.try_clone()?,
                pages: HashMap::new(),
                page_size,
                count,
            }),
        };
        at += sector;
        if records == 0 {
            continue;
        }
        file.seek(SeekFrom::Start(at))?;
        let mut reader = BufReader::with_capacity(1 << 16, &file);
        let mut block = vec![0; page_size + 8];
        for _ in 0..records {
            if !fill(&mut reader, &mut block)? {
                return Ok(found);
            }
            let number = u32_at(&block, 0)?;
            let page = &block[4..4 + page_size];
            let picked = (1..).map(|turn| page_size.checked_sub(200 * turn));
            let sum = picked
                .map_while(|at| at.filter(|at| *at > 0))
                .fold(start, |sum, at| sum.wrapping_add(u32::from(page[at])));
            if number == 0 || sum != u32_at(&block, 4 + page_size)? {
                return Ok(found);
            }
            // The first copy is the oldest.
            known.pages.entry(number).or_insert(at + 4);
            at += record;
        }
        at = at.next_multiple_of(sector);
    }
    Ok(found)
}

/// Tells whether the journal ends with the name of the file that groups the journals of several databases.
fn names_a_group(file: &mut File, length: u64) -> io::Result<bool> {
    let mut end = [0; 16];
    let Some(start) = length.checked_sub(16) else {
        return Ok(false);
    };
    file.seek(SeekFrom::Start(start))?;
    file.read_exact(&mut end)?;
    let size = u32_at(&end, 0)?;
    if end[8..] != JOURNAL_MAGIC || !(1..=4096).contains(&size) || u64::from(size) > start {
        return Ok(false);
    }
    file.seek(SeekFrom::Start(start - u64::from(size)))?;
    let mut name = vec![0; size as usize];
    file.read_exact(&mut name)?;
    let sum = name
        .iter()
        .fold(0u32, |sum, byte| sum.wrapping_add(*byte as i8 as u32));
    Ok(sum == u32_at(&end, 4)?)
}
