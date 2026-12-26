//! The lines of a table.

use std::{collections::HashSet, io, path::Path};

use super::{
    HEADER, Value, damaged, local_size,
    pages::Pages,
    record::{decode, size, varint},
    schema::{self, Column},
    u16_at, u32_at,
};

/// Pages between the first one of a table and its lines. Real files have five at the most.
const MAX_DEPTH: usize = 20;
/// Bytes of a line. An address has two million at the most in the browsers.
const MAX_LINE: usize = 16 << 20;
/// Bytes of the list of the tables, which stays in memory.
const MAX_LIST: usize = 16 << 20;

pub struct Database {
    pages: Pages,
    tables: Vec<Table>,
}

struct Table {
    name: String,
    root: u32,
    sql: String,
}

impl Database {
    /// Opens a database with the changes that its last user had left beside it. Nothing is written.
    pub fn open(path: &Path) -> io::Result<Self> {
        let mut database = Self {
            pages: Pages::open(path)?,
            tables: Vec::new(),
        };
        let (mut tables, mut total) = (Vec::new(), 0);
        for line in Lines::new(&database.pages, 1, 2 * schema::MAX_TEXT) {
            let (_, content) = line?;
            total += content.len();
            if total > MAX_LIST {
                return Err(damaged("list of tables too long"));
            }
            let values = decode(&content, 5)?;
            let [kind, name, _, root, sql] = &values[..] else {
                return Err(damaged("wrong list of tables"));
            };
            if kind.text() != Some("table") {
                continue;
            }
            // A virtual table has no page.
            let root = root.integer().and_then(|root| u32::try_from(root).ok());
            if let (Some(name), Some(root), Some(sql)) = (name.text(), root, sql.text()) {
                tables.push(Table {
                    name: name.into(),
                    root,
                    sql: sql.into(),
                });
            }
        }
        database.tables = tables;
        Ok(database)
    }

    fn table(&self, name: &str) -> io::Result<(&Table, Vec<Column>)> {
        let mut tables = self.tables.iter();
        let table = tables
            .find(|table| table.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| damaged("missing table"))?;
        Ok((table, schema::columns(&table.sql)?))
    }

    pub fn columns(&self, table: &str) -> io::Result<Vec<String>> {
        let (_, columns) = self.table(table)?;
        Ok(columns.into_iter().map(|column| column.name).collect())
    }

    /// Every line, in the order of their numbers, with the values of these columns. An error ends the list.
    pub fn lines<const N: usize>(
        &self,
        table: &str,
        wanted: [&str; N],
    ) -> io::Result<impl Iterator<Item = io::Result<[Value; N]>>> {
        let (table, columns) = self.table(table)?;
        let mut places = [0; N];
        for (place, name) in places.iter_mut().zip(wanted) {
            *place = columns
                .iter()
                .position(|column| column.name.eq_ignore_ascii_case(name))
                .ok_or_else(|| damaged("missing column"))?;
        }
        let most = places.iter().max().map_or(0, |last| last + 1);
        let lines = Lines::new(&self.pages, table.root, MAX_LINE);
        Ok(lines.map(move |line| {
            let (number, content) = line?;
            let values = decode(&content, most)?;
            Ok(places.map(|place| {
                if columns[place].is_line_number {
                    return Value::Integer(number);
                }
                match values.get(place) {
                    Some(value) => value.clone(),
                    None => columns[place].default.clone(),
                }
            }))
        }))
    }
}

struct Step {
    page: Vec<u8>,
    /// Where the header of the page starts.
    header: usize,
    is_leaf: bool,
    cells: usize,
    next: usize,
    /// Bytes of the lines read here. More than the page holds means that they lie on each other: a small file
    /// could give endless ones.
    used: usize,
}

/// Goes through the pages of a table. A page is never read twice, so a file that goes round in circles ends.
struct Lines<'a> {
    pages: &'a Pages,
    /// Bytes of the longest line that is accepted.
    longest: usize,
    path: Vec<Step>,
    seen: HashSet<u32>,
    first: Option<u32>,
    last: Option<i64>,
}

impl<'a> Lines<'a> {
    fn new(pages: &'a Pages, root: u32, longest: usize) -> Self {
        Self {
            pages,
            longest,
            path: Vec::new(),
            seen: HashSet::new(),
            first: Some(root),
            last: None,
        }
    }

    fn read(&mut self, number: u32) -> io::Result<Vec<u8>> {
        if !self.seen.insert(number) {
            return Err(damaged("page used twice"));
        }
        self.pages.read(number)
    }

    fn enter(&mut self, number: u32) -> io::Result<()> {
        if self.path.len() >= MAX_DEPTH {
            return Err(damaged("too deep"));
        }
        let page = self.read(number)?;
        let header = if number == 1 { HEADER } else { 0 };
        let is_leaf = match page[header] {
            0x0d => true,
            0x05 => false,
            _ => return Err(damaged("not a page of a table")),
        };
        self.path.push(Step {
            header,
            is_leaf,
            cells: u16_at(&page, header + 3)?,
            next: 0,
            used: 0,
            page,
        });
        Ok(())
    }

    fn advance(&mut self) -> io::Result<Option<(i64, Vec<u8>)>> {
        if let Some(root) = self.first.take() {
            self.enter(root)?;
        }
        while let Some(step) = self.path.last_mut() {
            let (header, turn) = (step.header, step.next);
            step.next += 1;
            if turn < step.cells {
                let list = header + if step.is_leaf { 8 } else { 12 };
                let at = u16_at(&step.page, list + 2 * turn)?;
                if step.is_leaf {
                    return self.line(at).map(Some);
                }
                let child = u32_at(&step.page, at)?;
                self.enter(child)?;
            } else if turn == step.cells && !step.is_leaf {
                let child = u32_at(&step.page, header + 8)?;
                self.enter(child)?;
            } else {
                self.path.pop();
            }
        }
        Ok(None)
    }

    /// Reads the line at this place of the last page.
    fn line(&mut self, mut at: usize) -> io::Result<(i64, Vec<u8>)> {
        let step = self.path.last_mut().ok_or_else(|| damaged("no page"))?;
        let page = &step.page;
        let start = at;
        let length = size(page, &mut at)?;
        if length > self.longest {
            return Err(damaged("line too long"));
        }
        let number = varint(page, &mut at)? as i64;
        if self.last.is_some_and(|last| last >= number) {
            return Err(damaged("lines out of order"));
        }
        self.last = Some(number);
        let local = local_size(length, self.pages.usable, true);
        let here = at.checked_add(local).and_then(|end| page.get(at..end));
        let mut content = here.ok_or_else(|| damaged("cut line"))?.to_vec();
        step.used += at + local - start;
        if step.used > page.len() {
            return Err(damaged("lines on each other"));
        }
        if local < length {
            let mut next = u32_at(page, at + local)?;
            while content.len() < length {
                let page = self.read(next)?;
                next = u32_at(&page, 0)?;
                let left = (length - content.len()).min(page.len() - 4);
                content.extend(&page[4..4 + left]);
            }
        }
        Ok((number, content))
    }
}

impl Iterator for Lines<'_> {
    type Item = io::Result<(i64, Vec<u8>)>;

    fn next(&mut self) -> Option<Self::Item> {
        let line = self.advance().transpose();
        if matches!(line, Some(Err(_))) {
            // What follows makes no sense any more.
            self.path.clear();
        }
        line
    }
}
