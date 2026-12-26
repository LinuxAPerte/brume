//! Makes a new database from lines.

use std::{cmp::Ordering, io};

use super::{
    HEADER, MAGIC, Value, damaged, local_size,
    record::{encode, write_varint},
};

const PAGE: usize = 4096;
/// The version of SQLite whose format is written.
const VERSION: u32 = 3_050_004;

pub struct NewTable<'a> {
    pub name: &'a str,
    pub sql: &'a str,
    pub lines: Vec<Vec<Value>>,
    pub index: Index<'a>,
}

/// Every table has one, whose lines are unique.
pub struct Index<'a> {
    pub name: &'a str,
    /// `None` for the one that SQLite makes by itself for a key.
    pub sql: Option<&'a str>,
    /// Columns of the table.
    pub columns: &'a [usize],
}

/// Returns the content of the file. Of two lines with the same values in the index, the first is kept.
pub fn build(tables: Vec<NewTable>) -> io::Result<Vec<u8>> {
    let mut file = File {
        pages: vec![Vec::new()],
    };
    let mut list = Vec::new();
    for table in tables {
        let mut keys: Vec<Vec<Value>> = Vec::new();
        for (line, number) in table.lines.iter().zip(1..) {
            let mut key: Vec<Value> = table
                .index
                .columns
                .iter()
                .map(|column| line[*column].clone())
                .collect();
            key.push(Value::Integer(number));
            keys.push(key);
        }
        keys.sort_by(|one, other| compare(one, other));
        let mut twice = Vec::new();
        keys.dedup_by(|next, kept| {
            let columns = kept.len() - 1;
            let is_same = compare(&next[..columns], &kept[..columns]).is_eq();
            if is_same {
                twice.extend(next[columns].integer());
            }
            is_same
        });
        twice.sort_unstable();
        let lines = table
            .lines
            .iter()
            .zip(1..)
            .filter(|(_, number)| twice.binary_search(number).is_err());
        let lines = lines.map(|(line, number)| (number, encode(line)));
        let root = file.table(lines)?;
        list.push(entry(
            "table",
            table.name,
            table.name,
            root,
            Some(table.sql),
        ));
        let root = file.index(keys.iter().map(|key| encode(key)))?;
        let index = table.index;
        list.push(entry("index", index.name, table.name, root, index.sql));
    }
    file.finish(&list)
}

fn entry(kind: &str, name: &str, table: &str, root: u32, sql: Option<&str>) -> Vec<Value> {
    vec![
        kind.into(),
        name.into(),
        table.into(),
        Value::Integer(root.into()),
        sql.map_or(Value::Null, Value::from),
    ]
}

/// The order of SQLite: nothing, numbers, texts, then other bytes.
fn compare(one: &[Value], other: &[Value]) -> Ordering {
    let rank = |value: &Value| match value {
        Value::Null => 0,
        Value::Integer(_) | Value::Real(_) => 1,
        Value::Text(_) => 2,
        Value::Blob(_) => 3,
    };
    let values = one.iter().zip(other);
    let orders = values.map(|(one, other)| match (one, other) {
        (Value::Integer(one), Value::Integer(other)) => one.cmp(other),
        (Value::Text(one), Value::Text(other)) | (Value::Blob(one), Value::Blob(other)) => {
            one.cmp(other)
        }
        _ => rank(one).cmp(&rank(other)),
    });
    orders.fold(Ordering::Equal, Ordering::then)
}

/// The cells of one page, already written, and the room that they take.
struct Page {
    kind: u8,
    cells: Vec<Vec<u8>>,
    /// Last child of a page that has some.
    last: Option<u32>,
    size: usize,
}

impl Page {
    fn new(kind: u8) -> Self {
        let is_leaf = kind & 8 != 0;
        Self {
            kind,
            cells: Vec::new(),
            last: None,
            size: if is_leaf { 8 } else { 12 },
        }
    }

    fn fits(&self, cell: &[u8]) -> bool {
        self.size + cell.len() + 2 <= PAGE
    }

    fn push(&mut self, cell: Vec<u8>) {
        self.size += cell.len() + 2;
        self.cells.push(cell);
    }

    fn pop(&mut self) -> io::Result<Vec<u8>> {
        let cell = self.cells.pop().ok_or_else(|| damaged("empty page"))?;
        self.size -= cell.len() + 2;
        Ok(cell)
    }

    fn write(&self, first: usize) -> Vec<u8> {
        let mut page = vec![0; PAGE];
        let (mut at, mut end) = (first, PAGE);
        let mut put = |bytes: &[u8]| {
            page[at..at + bytes.len()].copy_from_slice(bytes);
            at += bytes.len();
        };
        let start = PAGE - self.cells.iter().map(Vec::len).sum::<usize>();
        put(&[self.kind, 0, 0]);
        put(&(self.cells.len() as u16).to_be_bytes());
        put(&(start as u16).to_be_bytes());
        put(&[0]);
        if let Some(last) = self.last {
            put(&last.to_be_bytes());
        }
        for cell in &self.cells {
            end -= cell.len();
            put(&(end as u16).to_be_bytes());
        }
        let mut end = PAGE;
        for cell in &self.cells {
            end -= cell.len();
            page[end..end + cell.len()].copy_from_slice(cell);
        }
        page
    }
}

struct File {
    pages: Vec<Vec<u8>>,
}

impl File {
    fn add(&mut self, page: Vec<u8>) -> io::Result<u32> {
        self.pages.push(page);
        u32::try_from(self.pages.len()).map_err(|_| damaged("too many pages"))
    }

    /// Writes the end of a long content in its own pages, and returns the part that stays in the cell.
    fn split(&mut self, content: &[u8], is_table: bool) -> io::Result<Vec<u8>> {
        let (local, rest) = content.split_at(local_size(content.len(), PAGE, is_table));
        let mut next = 0u32;
        for part in rest.chunks(PAGE - 4).rev() {
            let mut page = [&next.to_be_bytes()[..], part].concat();
            page.resize(PAGE, 0);
            next = self.add(page)?;
        }
        let mut local = local.to_vec();
        if next != 0 {
            local.extend(next.to_be_bytes());
        }
        Ok(local)
    }

    fn table(&mut self, lines: impl Iterator<Item = (i64, Vec<u8>)>) -> io::Result<u32> {
        let (mut page, mut last) = (Page::new(0x0d), 0);
        // The pages of a level, each with the number of its last line.
        let mut level = Vec::new();
        for (number, content) in lines {
            let mut cell = Vec::new();
            write_varint(content.len() as u64, &mut cell);
            write_varint(number as u64, &mut cell);
            cell.extend(self.split(&content, true)?);
            if !page.fits(&cell) {
                level.push((self.add(page.write(0))?, last));
                page = Page::new(0x0d);
            }
            page.push(cell);
            last = number;
        }
        level.push((self.add(page.write(0))?, last));
        while level.len() > 1 {
            // A page has room for many more. The last one must not be alone in its group.
            const MOST: usize = 250;
            let mut above = Vec::new();
            let mut rest = &level[..];
            while !rest.is_empty() {
                let size = match rest.len() {
                    left if left <= MOST => left,
                    left if left == MOST + 1 => MOST - 1,
                    _ => MOST,
                };
                let (group, after) = rest.split_at(size);
                rest = after;
                let mut page = Page::new(0x05);
                for (child, number) in &group[..size - 1] {
                    let mut cell = child.to_be_bytes().to_vec();
                    write_varint(*number as u64, &mut cell);
                    page.push(cell);
                }
                let (child, number) = group[size - 1];
                page.last = Some(child);
                above.push((self.add(page.write(0))?, number));
            }
            level = above;
        }
        Ok(level[0].0)
    }

    /// The contents are sorted. Unlike the ones of a table, each is written once: also between two pages.
    fn index(&mut self, contents: impl Iterator<Item = Vec<u8>>) -> io::Result<u32> {
        let mut cells = Vec::new();
        for content in contents {
            let mut cell = Vec::new();
            write_varint(content.len() as u64, &mut cell);
            cell.extend(self.split(&content, false)?);
            cells.push(cell);
        }
        // Children of the level, one more than the cells between them.
        let mut children: Option<Vec<u32>> = None;
        loop {
            let mut above = (Vec::new(), Vec::new());
            let new = || Page::new(if children.is_some() { 0x02 } else { 0x0a });
            let mut below = children.iter().flatten().copied();
            let count = cells.len();
            let mut page = new();
            for (turn, cell) in cells.into_iter().enumerate() {
                let child = below.next();
                let cell = [
                    child.map_or(Vec::new(), |child| child.to_be_bytes().into()),
                    cell,
                ]
                .concat();
                if page.fits(&cell) {
                    page.push(cell);
                    continue;
                }
                // The next page needs a cell: the one before goes up when this one is the last.
                let up = if turn + 1 == count {
                    let up = page.pop()?;
                    let mut first = new();
                    first.push(cell);
                    let old = std::mem::replace(&mut page, first);
                    above.0.push((old, up));
                    continue;
                } else {
                    cell
                };
                above.0.push((std::mem::replace(&mut page, new()), up));
            }
            page.last = below.next();
            let mut next_cells = Vec::new();
            for (mut page, mut up) in above.0 {
                if children.is_some() {
                    // The child before the cell that goes up is the last of the page.
                    let rest = up.split_off(4);
                    page.last = Some(super::u32_at(&up, 0)?);
                    up = rest;
                }
                above.1.push(self.add(page.write(0))?);
                next_cells.push(up);
            }
            above.1.push(self.add(page.write(0))?);
            if let [root] = above.1[..] {
                return Ok(root);
            }
            (children, cells) = (Some(above.1), next_cells);
        }
    }

    fn finish(mut self, list: &[Vec<Value>]) -> io::Result<Vec<u8>> {
        let mut page = Page::new(0x0d);
        page.size += HEADER;
        for (values, number) in list.iter().zip(1u64..) {
            let content = encode(values);
            let mut cell = Vec::new();
            write_varint(content.len() as u64, &mut cell);
            write_varint(number, &mut cell);
            cell.extend(content);
            if !page.fits(&cell) {
                return Err(damaged("too many tables"));
            }
            page.push(cell);
        }
        let mut first = page.write(HEADER);
        first[..16].copy_from_slice(MAGIC);
        first[16..18].copy_from_slice(&(PAGE as u16).to_be_bytes());
        first[18..24].copy_from_slice(&[1, 1, 0, 64, 32, 32]);
        let count = u32::try_from(self.pages.len()).map_err(|_| damaged("too many pages"))?;
        // The number of changes comes twice: it says that the count of pages is right.
        for (at, value) in [
            (24, 1),
            (28, count),
            (40, 1),
            (44, 4),
            (56, 1),
            (92, 1),
            (96, VERSION),
        ] {
            first[at..at + 4].copy_from_slice(&value.to_be_bytes());
        }
        self.pages[0] = first;
        Ok(self.pages.concat())
    }
}
