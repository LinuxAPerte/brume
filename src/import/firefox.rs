//! Firefox, whose cookies are not encrypted.

use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use super::{
    Bookmark, Cookie, Found, ReadError, SameSite, Shelf, Visit, cookie_rules, keep_visit, optional,
    snapshot::Snapshot, visit,
};
use crate::storage::{
    limits::{self, Budget},
    sqlite::Database,
};

const BAR: &str = "toolbar_____";
/// The folders that Firefox makes itself. Their names are not shown.
const ROOTS: [&str; 4] = [BAR, "menu________", "unfiled_____", "mobile______"];
/// Folders inside of folders. Nobody has more, but a damaged file can go round in circles.
const MAX_DEPTH: u32 = 32;
/// The expiry of the cookies was in seconds, and is in milliseconds in recent versions. As seconds, this is
/// the year 5138.
const FIRST_MILLISECONDS: i64 = 100_000_000_000;

pub fn read(profile: &Path, copies: &Snapshot, now: i64) -> Result<Found, ReadError> {
    let (mut found, mut budget) = (Found::default(), Budget::default());
    if let Some(places) = copies.database(&profile.join("places.sqlite"))? {
        (found.bookmarks, found.has_bar) = bookmarks(&places, &mut budget)?;
        found.visits = visits(&places, &mut budget)?;
    }
    found.cookies = Some(match copies.database(&profile.join("cookies.sqlite"))? {
        Some(database) => cookies(&database, now, &mut budget)?,
        None => Vec::new(),
    });
    Ok(found)
}

/// A line of the tree of bookmarks.
struct Node {
    id: i64,
    kind: i64,
    title: String,
    page: Option<i64>,
    position: Option<i64>,
}

fn bookmarks(places: &Database, budget: &mut Budget) -> Result<(Vec<Bookmark>, bool), ReadError> {
    let columns = ["id", "type", "fk", "parent", "position", "title", "guid"];
    let (mut roots, mut tree) = (HashMap::new(), HashMap::<i64, Vec<Node>>::new());
    let lines = places.lines("moz_bookmarks", columns)?;
    for [id, kind, page, parent, position, title, guid] in lines.map_while(Result::ok) {
        let Some(id) = id.integer() else { continue };
        if let Some(root) = ROOTS.iter().find(|root| guid.text() == Some(root)) {
            roots.entry(*root).or_insert(id);
        }
        if let (Some(kind), Some(parent), Some(title)) =
            (kind.integer(), parent.integer(), optional(&title))
        {
            tree.entry(parent).or_default().push(Node {
                id,
                kind,
                title: limits::name(title.unwrap_or_default()).into(),
                page: page.integer(),
                position: position.integer(),
            });
        }
    }
    for children in tree.values_mut() {
        children.sort_by_key(|child| child.position);
    }

    let wanted: HashSet<i64> = tree
        .values()
        .flatten()
        .filter_map(|node| node.page)
        .collect();
    let lines = places.lines("moz_places", ["id", "url"])?;
    let pages: HashMap<i64, String> = lines
        .map_while(Result::ok)
        .filter_map(|[id, url]| Some((id.integer()?, url)))
        .filter(|(id, _)| wanted.contains(id))
        .filter_map(|(id, url)| {
            let url = url.text().filter(|url| url.len() <= limits::ADDRESS)?;
            Some((id, url.to_owned()))
        })
        .collect();
    let mut tree = Tree {
        lines: tree,
        pages,
        seen: roots.values().copied().collect(),
        shelf: Shelf {
            found: Vec::new(),
            budget,
        },
    };
    let mut has_bar = false;
    for root in ROOTS {
        if let Some(id) = roots.get(root) {
            tree.add_children(*id, "", MAX_DEPTH)?;
        }
        has_bar |= root == BAR && !tree.shelf.found.is_empty();
    }
    Ok((tree.shelf.found, has_bar))
}

struct Tree<'a> {
    /// What each folder holds.
    lines: HashMap<i64, Vec<Node>>,
    pages: HashMap<i64, String>,
    /// Each line serves once. A damaged file can put a folder in itself, twice: it would double at each level.
    seen: HashSet<i64>,
    shelf: Shelf<'a>,
}

impl Tree<'_> {
    fn add_children(&mut self, parent: i64, folder: &str, depth: u32) -> Result<(), ReadError> {
        for child in self.lines.remove(&parent).unwrap_or_default() {
            if !self.seen.insert(child.id) {
                continue;
            }
            let url = child.page.and_then(|page| self.pages.get(&page));
            match (child.kind, url) {
                (1, Some(url)) => self.shelf.add(&child.title, url, folder)?,
                (2, _) if depth > 0 => {
                    let folder = limits::subfolder(folder, &child.title);
                    self.add_children(child.id, &folder, depth - 1)?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}

fn visits(places: &Database, budget: &mut Budget) -> Result<Vec<Visit>, ReadError> {
    let columns = ["url", "title", "visit_count", "last_visit_date", "hidden"];
    let lines = places.lines("moz_places", columns)?.map_while(Result::ok);
    Ok(lines
        .filter_map(|[url, title, count, last, hidden]| {
            let last = last.integer()? / 1_000_000;
            visit([&url, &title, &count, &hidden], last)
        })
        .map(|visit| keep_visit(budget, visit))
        .collect::<Result<_, _>>()?)
}

/// Cookies of the ordinary tabs. Those of the containers, and those that a site only gets inside of another
/// one, would mean something else in Brume.
fn cookies(database: &Database, now: i64, budget: &mut Budget) -> Result<Vec<Cookie>, ReadError> {
    let columns = [
        "originAttributes",
        "name",
        "value",
        "host",
        "path",
        "expiry",
        "isSecure",
        "isHttpOnly",
        "sameSite",
    ];
    let lines = database.lines("moz_cookies", columns)?;
    Ok(lines
        .map_while(Result::ok)
        .filter_map(
            |[
                tab,
                name,
                value,
                host,
                path,
                expiry,
                secure,
                http_only,
                same_site,
            ]| {
                let expiry = expiry.integer()?;
                (tab.text()?.is_empty()).then_some(())?;
                Some(Cookie {
                    name: name.text()?.into(),
                    value: value.text()?.into(),
                    host: host.text()?.into(),
                    path: path.text()?.into(),
                    expires: if expiry >= FIRST_MILLISECONDS {
                        expiry / 1000
                    } else {
                        expiry
                    },
                    is_secure: secure.integer()? != 0,
                    is_http_only: http_only.integer()? != 0,
                    same_site: match same_site.integer()? {
                        0 => SameSite::None,
                        2 => SameSite::Strict,
                        // Without a choice of the site, it is what browsers do.
                        _ => SameSite::Lax,
                    },
                })
            },
        )
        .filter(|cookie| cookie.expires > now)
        .filter_map(cookie_rules::accepted)
        .filter_map(|cookie| {
            let texts = [&cookie.name, &cookie.value, &cookie.host, &cookie.path].map(String::len);
            let is_short = texts.iter().sum::<usize>() <= limits::ADDRESS;
            is_short.then(|| budget.keep(cookie, &texts))
        })
        .collect::<Result<_, _>>()?)
}
