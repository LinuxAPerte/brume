//! Lists and versions made to mislead: the same version again, an old signature under a new name, and a list without end.

use serde_json::json;

use super::*;

/// The version under test, as the list and the signature write it.
const SAME: &str = env!("CARGO_PKG_VERSION");

#[test]
fn the_same_version_is_never_offered_again() {
    // The list says the truth, then it lies: the signed text still names the version that is already there.
    for (listed, trouble) in [(SAME, json!(null)), (VERSION, json!("older"))] {
        let github = GitHub::with(Published {
            listed,
            signed: SAME,
            ..Published::new(b"MZ")
        });
        let profile = github.profile();
        let browser = github.start(&profile);
        browser.until(IS_IDLE);
        assert_eq!(browser.get("S.update.trouble"), trouble);
        assert_eq!(browser.get(SHOWN), json!([false, null, null]));
        assert!(!github.asked().iter().any(|path| path.ends_with(".exe")));
        browser.close();
    }
}

#[test]
fn a_list_without_end_is_not_read() {
    // The same list is read when it is short: only its size is refused.
    for (count, trouble) in [(10, json!(null)), (150_000, json!("unexpected"))] {
        let old = r#"{ "tag_name": "v0.0.1", "prerelease": true, "assets": [] }"#;
        let list = format!("[{}]", vec![old; count].join(","));
        let github = GitHub::serve(&[(LIST, Answer::Reply("200 OK", list.leak()))]);
        let profile = github.profile();
        let browser = github.start(&profile);
        browser.until(IS_IDLE);
        assert_eq!(browser.get("S.update.trouble"), trouble);
        assert_eq!(browser.get(SHOWN), json!([false, null, null]));
        assert_eq!(github.asked(), [LIST]);
        browser.close();
    }
}
