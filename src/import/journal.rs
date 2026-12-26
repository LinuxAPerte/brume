//! What each import added, so that it can be undone. No password and no value of a cookie is written here.

use std::{io, path::PathBuf};

use serde::{Deserialize, Serialize};

use super::Browser;
use crate::storage::{files, sealed};

const PURPOSE: &str = "imports";
const MAX_RECORDS: usize = 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AddedBookmark {
    pub title: String,
    pub url: String,
    pub folder: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CookieKey {
    pub name: String,
    pub host: String,
    pub path: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub id: u32,
    /// `None` for a file of passwords.
    pub browser: Option<Browser>,
    pub profile: String,
    /// Seconds since 1970.
    pub date: i64,
    pub bookmarks: Vec<AddedBookmark>,
    /// Number of pages added to the history, which knows them.
    pub pages: usize,
    pub cookies: Vec<CookieKey>,
    /// Sites that joined the list of the kept ones.
    pub sites: Vec<String>,
    /// Numbers in the vault.
    pub logins: Vec<u32>,
}

#[derive(Default, Serialize, Deserialize)]
struct Content {
    /// Never used again, even after an import was undone.
    last_id: u32,
    records: Vec<Record>,
}

pub struct Journal {
    path: PathBuf,
    content: Content,
}

impl Journal {
    pub fn load(path: PathBuf) -> io::Result<Self> {
        let content = match sealed::read(&path, PURPOSE) {
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                files::set_aside(&path)?;
                Content::default()
            }
            content => content?,
        };
        Ok(Self { path, content })
    }

    pub fn records(&self) -> &[Record] {
        &self.content.records
    }

    /// Number of the import that starts.
    pub fn next_id(&self) -> u32 {
        self.content.last_id + 1
    }

    /// Replaces the record of an import that goes on.
    pub fn write(&mut self, record: Record) -> io::Result<()> {
        self.content.last_id = self.content.last_id.max(record.id);
        self.content.records.retain(|known| known.id != record.id);
        self.content.records.push(record);
        // The oldest ones cannot be undone any more.
        let extra = self.content.records.len().saturating_sub(MAX_RECORDS);
        self.content.records.drain(..extra);
        self.save()
    }

    pub fn remove(&mut self, id: u32) -> io::Result<()> {
        self.content.records.retain(|record| record.id != id);
        self.save()
    }

    fn save(&self) -> io::Result<()> {
        sealed::write_if_possible(&self.path, PURPOSE, &self.content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg_attr(
        not(windows),
        ignore = "Linux has no safe place for the key yet: nothing is written"
    )]
    fn numbers_are_never_used_twice() {
        let folder = std::env::temp_dir().join(format!("brume-journal-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("imports.bin");
        let mut journal = Journal::load(file.clone()).unwrap();
        assert_eq!(journal.next_id(), 1);
        let mut record = Record {
            id: 1,
            browser: Some(Browser::Firefox),
            sites: vec!["a.example".into()],
            ..Record::default()
        };
        journal.write(record.clone()).unwrap();
        record.logins = vec![4];
        journal.write(record.clone()).unwrap();
        let mut journal = Journal::load(file.clone()).unwrap();
        assert_eq!(journal.records(), [record]);
        journal.remove(1).unwrap();
        assert_eq!(Journal::load(file).unwrap().next_id(), 2);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
