//! What another browser gives, site by site, before anything is imported.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use url::Url;

use super::{Cookie, Found, Visit};
use crate::privacy::site::{site_of, site_of_host};

/// A site that the user can choose.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteRow {
    pub site: String,
    pub bookmarks: usize,
    pub pages: usize,
    pub cookies: usize,
    /// Number of times that its pages were opened.
    pub visits: u64,
    pub is_tracker: bool,
}

/// Data that is ready to be imported, without duplicates and grouped by site.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    #[serde(skip)]
    found: Found,
    pub sites: Vec<SiteRow>,
    pub has_cookies: bool,
    /// Addresses that are not those of a site, such as the pages of the browser itself.
    pub left_out: usize,
    /// Bookmarks that were there twice.
    pub duplicates: usize,
}

impl Preview {
    pub fn new(mut found: Found, is_tracker: impl Fn(&str) -> bool) -> Self {
        let before = found.bookmarks.len() + found.visits.len();
        found
            .bookmarks
            .retain(|bookmark| web_site(&bookmark.url).is_some());
        found.visits = merged(found.visits);
        let left_out = before - found.bookmarks.len() - found.visits.len();
        let mut known = HashSet::new();
        let all = found.bookmarks.len();
        found
            .bookmarks
            .retain(|bookmark| known.insert((bookmark.url.clone(), bookmark.folder.clone())));

        let mut sites: BTreeMap<String, SiteRow> = BTreeMap::new();
        let mut add = |site: Option<String>, count: &dyn Fn(&mut SiteRow)| {
            if let Some(site) = site {
                count(sites.entry(site).or_default());
            }
        };
        for bookmark in &found.bookmarks {
            add(web_site(&bookmark.url), &|row| row.bookmarks += 1);
        }
        for visit in &found.visits {
            add(web_site(&visit.url), &|row| {
                row.pages += 1;
                row.visits += u64::from(visit.count);
            });
        }
        for cookie in found.cookies.iter().flatten() {
            add(Some(cookie_site(cookie)), &|row| row.cookies += 1);
        }
        let mut sites: Vec<_> = sites
            .into_iter()
            .map(|(site, row)| SiteRow {
                is_tracker: row.bookmarks == 0 && is_tracker(&site),
                site,
                ..row
            })
            .collect();
        // The sites that matter most to the user come first.
        sites.sort_by_key(|row| std::cmp::Reverse((row.bookmarks > 0, row.visits, row.cookies)));
        Self {
            sites,
            has_cookies: found.cookies.is_some(),
            left_out,
            duplicates: all - found.bookmarks.len(),
            found,
        }
    }

    /// The data of these sites only.
    pub fn choose(self, sites: &BTreeSet<String>) -> Found {
        let is_chosen = |url: &str| web_site(url).is_some_and(|site| sites.contains(&site));
        let mut found = self.found;
        found.bookmarks.retain(|bookmark| is_chosen(&bookmark.url));
        found.visits.retain(|visit| is_chosen(&visit.url));
        if let Some(cookies) = &mut found.cookies {
            cookies.retain(|cookie| sites.contains(&cookie_site(cookie)));
        }
        found
    }
}

fn web_site(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    matches!(url.scheme(), "http" | "https")
        .then(|| site_of(&url))
        .flatten()
}

fn cookie_site(cookie: &Cookie) -> String {
    site_of_host(cookie.host.trim_start_matches('.'))
}

/// Visits of real sites, without what can be secret in an address. The same page counts once.
fn merged(visits: Vec<Visit>) -> Vec<Visit> {
    let mut merged: HashMap<String, Visit> = HashMap::new();
    for visit in visits {
        let Some(mut url) = Url::parse(&visit.url)
            .ok()
            .filter(|url| matches!(url.scheme(), "http" | "https"))
        else {
            continue;
        };
        url.set_fragment(None);
        // Neither fails for an address of the web.
        let _ = url.set_username("");
        let _ = url.set_password(None);
        let url = String::from(url);
        match merged.get_mut(&url) {
            Some(known) => {
                known.count = known.count.saturating_add(visit.count);
                if visit.last > known.last {
                    known.last = visit.last;
                    known.title = visit.title;
                }
            }
            None => {
                merged.insert(url.clone(), Visit { url, ..visit });
            }
        }
    }
    let mut merged: Vec<_> = merged.into_values().collect();
    merged.sort_by(|a, b| (b.last, &a.url).cmp(&(a.last, &b.url)));
    merged
}
