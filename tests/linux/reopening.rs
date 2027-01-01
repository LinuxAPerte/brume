//! The tabs come back after a sudden stop, when the user agrees, and never after a normal end.

use std::{thread, time::Duration};

use serde_json::{Value, json};

use crate::{
    desk::Desk,
    harness::wait_until,
    server::{Answer, Site},
};

fn site() -> Site {
    Site::start(&[
        ("/one", Answer::Page("<title>One</title>one")),
        ("/two", Answer::Page("<title>Two</title>two")),
    ])
}

/// Opens both pages and waits until their addresses are in the file.
fn open_both(desk: &Desk, site: &Site) {
    wait_until("the first page", || site.count("/one") > 0);
    desk.run(json!({ "cmd": "navigate", "input": site.url("/two"), "newTab": true }));
    wait_until("the second page", || site.count("/two") > 0);
    wait_until("the addresses are written", || desk.has("session.bin"));
    // The writing of the last page can be the next one.
    thread::sleep(Duration::from_secs(3));
}

fn addresses(desk: &Desk) -> Vec<String> {
    let state = desk.state();
    let tabs = state["tabs"]["list"].as_array().into_iter().flatten();
    let addresses = tabs.filter_map(|tab| tab["url"].as_str());
    addresses
        .filter(|url| url.starts_with("http"))
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_tabs_come_back_after_a_sudden_stop_and_not_after_a_normal_end() {
    for interface in ["--web", "--native"] {
        let site = site();
        let options = [interface, "--steered"];
        let mut desk = Desk::start_with_keyring(&options, &json!({}), &site.url("/one"));
        open_both(&desk, &site);
        for clear in ["127.0.0.1", "/two"] {
            assert_eq!(desk.holders_of(clear), [""; 0], "{clear} can be read");
        }

        desk.start_after_a_sudden_stop("");
        wait_until("the question", || desk.state()["offer"]["kind"] == "reopen");
        assert_eq!(desk.state()["offer"]["count"], 2);
        assert_eq!(addresses(&desk), [""; 0], "nobody has agreed yet");
        desk.run(json!({ "cmd": "answer-offer", "offer": "reopen", "accepts": true }));
        let both = [site.url("/one"), site.url("/two")];
        wait_until("the tabs", || addresses(&desk) == both);
        thread::sleep(Duration::from_secs(3));

        desk.start_again("");
        assert!(!desk.has("session.bin") || desk.state()["offer"].is_null());
        wait_until("the keyring", || {
            desk.state()["settings"]["canKeep"] == true
        });
        thread::sleep(Duration::from_secs(2));
        assert_eq!(desk.state()["offer"], Value::Null, "{interface}");
        assert_eq!(addresses(&desk), [""; 0]);
    }
}

/// Nothing is left between the end and the next start either.
#[test]
fn a_normal_end_erases_the_addresses() {
    let site = site();
    let mut desk = Desk::start_with_keyring(&["--steered"], &json!({}), &site.url("/one"));
    open_both(&desk, &site);
    desk.close();
    assert!(!desk.has("session.bin"));
}

/// The setting for those who want their tabs each time: the question is not asked.
#[test]
fn the_tabs_come_back_at_each_start_when_the_user_wants_it() {
    let site = site();
    let settings = json!({ "reopenTabs": true });
    let mut desk = Desk::start_with_keyring(&["--steered"], &settings, &site.url("/one"));
    open_both(&desk, &site);
    let both = [site.url("/one"), site.url("/two")];
    for _ in 0..2 {
        desk.start_again("");
        wait_until("the tabs", || addresses(&desk) == both);
        assert_eq!(desk.state()["offer"], Value::Null);
        thread::sleep(Duration::from_secs(3));
    }
}
