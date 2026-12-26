//! The rule that keeps the pages encrypted. The engine asks the browser what it may open, but not always
//! before the request leaves: the rule stays on every page, and names the sites that may do without.

use std::collections::BTreeSet;

use gtk::glib;
use serde_json::{Value, json};

/// The addresses of this computer, see `privacy::https::is_local`.
const LOCAL: [&str; 3] = [
    r"([^/@]*\.)?localhost",
    r"127\.[0-9]*\.[0-9]*\.[0-9]*",
    r"\[::1\]",
];

pub(super) fn rules(sites: &BTreeSet<String>) -> glib::Bytes {
    let block = rule("^http://", "block");
    let local = LOCAL.map(str::to_owned).into_iter();
    // The engine refuses the whole list for one letter outside ASCII, which no address has.
    let named = sites.iter().filter(|site| site.is_ascii()).map(|site| {
        let name = site
            .replace('.', r"\.")
            .replace('[', r"\[")
            .replace(']', r"\]");
        format!(r"([^/@]*\.)?{name}")
    });
    // What comes before an `@` is a password, not the name of the site.
    let spared = local.chain(named).map(|host| {
        rule(
            &format!("^http://([^/@]*@)?{host}(:[0-9]*)?/"),
            "ignore-previous-rules",
        )
    });
    let rules: Vec<_> = std::iter::once(block).chain(spared).collect();
    glib::Bytes::from_owned(Value::from(rules).to_string().into_bytes())
}

fn rule(filter: &str, action: &str) -> Value {
    json!({
        "trigger": {
            "url-filter": filter,
            "resource-type": ["document"],
            "load-context": ["top-frame"],
        },
        "action": { "type": action },
    })
}
