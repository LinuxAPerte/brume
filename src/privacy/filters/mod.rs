//! Filter lists in Adblock syntax, prepared for the two parts of the blocker: network filters
//! become `declarativeNetRequest` rules applied by the engine, and page element filters become
//! style sheets.

mod cosmetic;
mod domains;
mod options;
mod parse;
mod preprocess;
mod regex;
mod rules;
#[cfg(test)]
mod tests;
mod types;

use std::collections::HashSet;

pub use cosmetic::{Cosmetics, PageStyle};
use parse::Line;

/// Static rules made from filter lists.
pub struct Compiled {
    rules: Vec<rules::Rule>,
    pub stats: Stats,
}

impl Compiled {
    /// Content of the rule file of the extension.
    #[cfg(any(windows, test))]
    pub fn for_extension(&self) -> String {
        rules::to_json(&self.rules)
    }

    /// The same rules for WebKit. Those that it cannot express are counted as skipped.
    #[cfg(any(target_os = "linux", test))]
    pub fn for_webkit(&mut self) -> String {
        let (json, lost) = rules::webkit::to_json(&self.rules);
        self.stats.skipped += lost;
        json
    }
}

/// What became of the network filters. Page element filters are not counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Stats {
    /// Network filters found in the lists, duplicates included.
    pub network_filters: usize,
    /// Rules produced. One rule often covers many filters.
    pub rules: usize,
    /// Rules that stop a request. They have the ids 1 to `blocking_rules`.
    pub blocking_rules: usize,
    /// Hosts blocked as a whole, whatever the page.
    pub blocked_hosts: usize,
    /// Network filters that no rule can express.
    pub skipped: usize,
}

/// Converts the network filters of `lists`, given as raw texts. Never fails: a line that cannot be
/// converted is skipped and counted.
pub fn compile(lists: &[String]) -> Compiled {
    let mut stats = Stats::default();
    let mut filters = Vec::new();
    let mut disabled = HashSet::new();
    for line in lists.iter().flat_map(|list| preprocess::active_lines(list)) {
        let found = match parse::parse(line) {
            Line::Other => continue,
            Line::Unsupported => {
                stats.skipped += 1;
                1
            }
            Line::Disable(filter) => {
                disabled.insert(filter);
                1
            }
            Line::Network(found) => {
                let count = found.len();
                filters.extend(found);
                count
            }
        };
        stats.network_filters += found;
    }
    filters.retain(|filter| !disabled.contains(filter));

    let built = rules::build(&filters);
    stats.skipped += built.skipped;
    stats.rules = built.rules.len();
    stats.blocking_rules = built.blocking_rules;
    stats.blocked_hosts = built.blocked_hosts;
    Compiled {
        rules: built.rules,
        stats,
    }
}
