//! Pages visited in another browser before the import. Brume never adds its own visits. They only serve the
//! suggestions of the address bar.

use std::{collections::HashSet, io, path::PathBuf};

use serde::{Deserialize, Serialize};

use super::{files, sealed};
use crate::import::Visit;

const PURPOSE: &str = "history";
/// The most recent pages are kept beyond this number.
const MAX_PAGES: usize = 20_000;

#[derive(Serialize, Deserialize)]
struct Page {
    url: String,
    title: String,
    count: u32,
    last: i64,
    /// Number of the import that brought it.
    import: u32,
}

#[derive(Default)]
pub struct History {
    path: PathBuf,
    pages: Vec<Page>,
}

/// A page to suggest.
#[derive(Debug, PartialEq, Serialize)]
pub struct Match<'a> {
    pub url: &'a str,
    pub title: &'a str,
}

impl History {
    /// A file that this user cannot open is set aside: it can only be imported again.
    pub fn load(path: PathBuf) -> io::Result<Self> {
        let pages = match sealed::read(&path, PURPOSE) {
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                files::set_aside(&path)?;
                Vec::new()
            }
            pages => pages?,
        };
        Ok(Self { path, pages })
    }

    pub fn len(&self) -> usize {
        self.pages.len()
    }

    /// Returns the number of new pages.
    pub fn add(&mut self, import: u32, visits: Vec<Visit>) -> io::Result<usize> {
        let known: HashSet<_> = self.pages.iter().map(|page| page.url.clone()).collect();
        let mut new: Vec<_> = visits
            .into_iter()
            .filter(|visit| !known.contains(&visit.url))
            .map(|visit| Page {
                url: visit.url,
                title: visit.title,
                count: visit.count,
                last: visit.last,
                import,
            })
            .collect();
        new.sort_by_key(|page| std::cmp::Reverse(page.last));
        new.truncate(MAX_PAGES.saturating_sub(self.pages.len()));
        let added = new.len();
        self.pages.append(&mut new);
        self.save()?;
        Ok(added)
    }

    pub fn remove_import(&mut self, import: u32) -> io::Result<()> {
        self.pages.retain(|page| page.import != import);
        self.save()
    }

    pub fn clear(&mut self) -> io::Result<()> {
        self.pages.clear();
        self.save()
    }

    pub fn title_of(&self, url: &str) -> Option<&str> {
        let page = self.pages.iter().find(|page| page.url == url)?;
        Some(&page.title)
    }

    /// Pages whose address or title has every word of `text`, the most visited first.
    pub fn search(&self, text: &str, count: usize) -> Vec<Match<'_>> {
        let words: Vec<_> = text.split_whitespace().map(str::to_lowercase).collect();
        if words.is_empty() {
            return Vec::new();
        }
        // Asked at each key, for thousands of pages: they share one piece of memory.
        let mut line = String::new();
        let has_words = |page: &&Page| {
            line.clear();
            line.extend([&page.url, " ", &page.title]);
            if line.is_ascii() {
                line.make_ascii_lowercase();
            } else {
                line = line.to_lowercase();
            }
            words.iter().all(|word| line.contains(word))
        };
        let mut found: Vec<_> = self.pages.iter().filter(has_words).collect();
        found.sort_by_key(|page| std::cmp::Reverse((page.count, page.last)));
        found
            .into_iter()
            .take(count)
            .map(|page| Match {
                url: &page.url,
                title: &page.title,
            })
            .collect()
    }

    fn save(&self) -> io::Result<()> {
        if self.pages.is_empty() {
            return match std::fs::remove_file(&self.path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            };
        }
        sealed::write_if_possible(&self.path, PURPOSE, &self.pages)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visit(url: &str, title: &str, count: u32) -> Visit {
        Visit {
            url: url.into(),
            title: title.into(),
            count,
            last: i64::from(count),
        }
    }

    #[test]
    #[cfg_attr(
        not(windows),
        ignore = "Linux has no safe place for the key yet: nothing is written"
    )]
    fn suggests_imported_pages_and_forgets_an_import() {
        let folder = std::env::temp_dir().join(format!("brume-history-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("history.bin");
        let mut history = History::load(file.clone()).unwrap();
        let first = vec![
            visit("https://a.example/pain", "Recette", 2),
            visit("https://b.example/", "Le Pain d’Été", 9),
        ];
        assert_eq!(history.add(1, first).unwrap(), 2);
        let second = vec![
            visit("https://b.example/", "Again", 1),
            visit("https://c.example/", "Autre", 1),
        ];
        assert_eq!(history.add(2, second).unwrap(), 1);
        let bytes = std::fs::read(&file).unwrap();
        assert!(!bytes.windows(7).any(|part| part == b"example"));

        let mut history = History::load(file.clone()).unwrap();
        let urls = |history: &History, text: &str| -> Vec<String> {
            let found = history.search(text, 5);
            found.iter().map(|page| page.url.to_owned()).collect()
        };
        let both = ["https://b.example/", "https://a.example/pain"];
        assert_eq!(urls(&history, "PAIN"), both);
        assert_eq!(urls(&history, " pain été "), ["https://b.example/"]);
        assert_eq!(
            history.title_of("https://b.example/"),
            Some("Le Pain d’Été")
        );
        assert_eq!(history.title_of("https://b.example"), None);
        assert!(urls(&history, "  ").is_empty() && urls(&history, "nothing").is_empty());

        history.remove_import(1).unwrap();
        assert_eq!(history.len(), 1);
        history.clear().unwrap();
        assert!(!file.exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
