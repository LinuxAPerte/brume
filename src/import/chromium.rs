//! Chrome, Edge and Brave. Their cookies and passwords are protected, and Brume leaves them alone: the
//! files that hold them are never opened.

use std::{fs, io, path::Path};

use serde::Deserialize;

use super::{
    Bookmark, Found, ReadError, Shelf, Visit, extensions, keep_visit, snapshot::Snapshot, visit,
};
use crate::{
    extensions::links::ARE_ASKED,
    storage::limits::{self, Budget},
};

/// Seconds between 1601, where these browsers start, and 1970.
const EPOCH: i64 = 11_644_473_600;
/// Bytes of the file of the bookmarks. In memory it takes much more room. This is about 40,000 bookmarks.
const MAX_BOOKMARKS: u64 = 16 << 20;

pub fn read(profile: &Path, copies: &Snapshot) -> Result<Found, ReadError> {
    let mut budget = Budget::default();
    let (bookmarks, has_bar) = bookmarks(&profile.join("Bookmarks"), copies, &mut budget)?;
    Ok(Found {
        bookmarks,
        has_bar,
        visits: visits(&profile.join("History"), copies, &mut budget)?,
        cookies: None,
        // They are only offered with the link of their store.
        extensions: if ARE_ASKED {
            extensions::read(profile)
        } else {
            Vec::new()
        },
    })
}

/// The other values of the file are not kept: they could be anything.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Node {
    name: String,
    url: Option<String>,
    children: Vec<Node>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Roots {
    bookmark_bar: Node,
    other: Node,
    synced: Node,
}

#[derive(Deserialize)]
struct Tree {
    #[serde(default)]
    roots: Roots,
}

fn bookmarks(
    file: &Path,
    copies: &Snapshot,
    budget: &mut Budget,
) -> Result<(Vec<Bookmark>, bool), ReadError> {
    let Some(copy) = copies.copy(file, &[])? else {
        return Ok(Default::default());
    };
    if fs::metadata(&copy)?.len() > MAX_BOOKMARKS {
        return Err(ReadError::Damaged);
    }
    let tree: Tree = serde_json::from_slice(&fs::read(copy)?).map_err(|_| ReadError::Damaged)?;
    let mut shelf = Shelf {
        found: Vec::new(),
        budget,
    };
    // The bar holds what the user sees first.
    add_children(&tree.roots.bookmark_bar, "", &mut shelf)?;
    let has_bar = !shelf.found.is_empty();
    for root in [tree.roots.other, tree.roots.synced] {
        add_children(&root, "", &mut shelf)?;
    }
    Ok((shelf.found, has_bar))
}

/// The JSON reader limits the depth.
fn add_children(node: &Node, folder: &str, shelf: &mut Shelf) -> io::Result<()> {
    for child in &node.children {
        match &child.url {
            Some(url) => shelf.add(&child.name, url, folder)?,
            None => add_children(child, &limits::subfolder(folder, &child.name), shelf)?,
        }
    }
    Ok(())
}

fn visits(file: &Path, copies: &Snapshot, budget: &mut Budget) -> Result<Vec<Visit>, ReadError> {
    let Some(database) = copies.database(file)? else {
        return Ok(Vec::new());
    };
    let columns = ["url", "title", "visit_count", "last_visit_time", "hidden"];
    // A line that makes no sense is not worth losing the others.
    let lines = database.lines("urls", columns)?.map_while(Result::ok);
    Ok(lines
        .filter_map(|[url, title, count, last, hidden]| {
            let last = last.integer()? / 1_000_000 - EPOCH;
            visit([&url, &title, &count, &hidden], last)
        })
        .map(|visit| keep_visit(budget, visit))
        .collect::<Result<_, _>>()?)
}
