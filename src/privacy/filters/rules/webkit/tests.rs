use serde_json::{Value, json};

use super::*;
use crate::privacy::filters::{
    parse::{self, Line},
    rules,
};

fn written(list: &[&str]) -> Vec<Value> {
    let filters = list.iter().flat_map(|line| match parse::parse(line) {
        Line::Network(filters) => filters,
        _ => panic!("{line} is not a network filter"),
    });
    let built = rules::build(&filters.collect::<Vec<_>>());
    serde_json::from_str(&to_json(&built.rules).0).unwrap()
}

fn addresses(list: &[&str]) -> Vec<String> {
    let rules = written(list);
    let filters = rules.iter().map(|rule| &rule["trigger"]["url-filter"]);
    filters
        .map(|filter| filter.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_host_is_blocked_once_with_its_subdomains() {
    let found = addresses(&["||ads.test^", "||cdn.ads.test^", "||other.test^"]);
    assert_eq!(
        found,
        [
            r"^[^:]+://+([^:/]+\.)?ads\.test[:/]",
            r"^[^:]+://+([^:/]+\.)?other\.test[:/]",
        ]
    );
}

#[test]
fn exceptions_follow_the_blocking_rules_and_precede_the_important_ones() {
    let list = [
        "@@||good.test^$script",
        "||sure.test^$important",
        "||ads.test^",
    ];
    let rules = written(&list);
    let kinds: Vec<_> = rules.iter().map(|rule| &rule["action"]["type"]).collect();
    assert_eq!(kinds, ["block", "ignore-previous-rules", "block"]);
    assert_eq!(rules[1]["trigger"]["resource-type"], json!(["script"]));
}

#[test]
fn an_allowed_page_keeps_everything_it_loads() {
    let rules = written(&["||ads.test^", "@@||shop.test^$document"]);
    let page = r"^[^:]+://+([^:/]+\.)?shop\.test[:/]";
    assert!(rules.iter().any(|rule| {
        rule["trigger"]["url-filter"] == ".*" && rule["trigger"]["if-top-url"] == json!([page])
    }));
}

#[test]
fn separators_and_ends_keep_their_meaning() {
    assert_eq!(
        addresses(&["/banner^", "|https://a.test/x*y.js|"]),
        [
            format!("/banner{SEPARATOR}"),
            "/banner$".to_owned(),
            r"^https://a\.test/x.*y\.js$".to_owned(),
        ]
    );
}

#[test]
fn expressions_that_webkit_cannot_read_are_left_out() {
    for refused in ["a|b", "a{2}", r"\bads", "(?=x)", r"[\d]", "a^b", "é"] {
        assert_eq!(from_regex(refused), None, "{refused}");
    }
    let accepted = from_regex(r"^https:\/\/[a-z]+\d(?:x)*?\.js$");
    assert_eq!(accepted.as_deref(), Some(r"^https://[a-z]+[0-9](x)*\.js$"));
}

#[test]
fn the_first_rules_go_when_there_are_too_many() {
    for (count, expected) in [(0, "[1,22,3]"), (1, "[22,3]"), (2, "[3]"), (3, "[]")] {
        let mut list = List {
            json: b"[1,22,3,".to_vec(),
            starts: vec![1, 3, 6],
        };
        list.forget(count);
        assert_eq!(list.end(), expected);
    }
    assert_eq!(to_json(&[]), ("[]".to_owned(), 0));
}
