//! A page that makes the user click quickly, or repeat a key, then asks for something: what is already on its way must
//! not answer for the user.

use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    PAPER,
    desk::{Desk, GESTURE},
    harness::wait_until,
    server::{Answer, Site},
};

/// Asks for the place of the user at the third click. A computer without this service gives another error once it is
/// allowed.
const GAME: &str = r"<!doctype html><title>Game</title><body><script>
let count = 0;
onmousedown = () => {
    fetch('/clicked');
    if (++count === 3) navigator.geolocation.getCurrentPosition(
        () => fetch('/given'),
        (error) => fetch(error.code === error.PERMISSION_DENIED ? '/refused' : '/given'),
    );
};
fetch('/ready');
</script>";

/// The question is on the screen, after many clicks at the place where it appears.
fn played(options: &[&str]) -> (Site, Desk) {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(GAME)),
        ("/ready", text),
        ("/clicked", text),
        ("/given", text),
        ("/refused", text),
    ]);
    let desk = Desk::start_with(options, &json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    // The first click may only close the list of the address bar.
    let (x, y) = desk.allow_place();
    desk.click(x, y);
    desk.act(&["click", "--repeat", "20", "--delay", "150", "1"]);
    wait_until("the question or its answer", || {
        is_asked(&desk) || answers(&site) > 0
    });
    thread::sleep(GESTURE);
    assert_eq!(answers(&site), 0, "a click that was on its way answered");
    (site, desk)
}

fn is_asked(desk: &Desk) -> bool {
    desk.pixels(PAPER).len() > 30_000
}

fn answers(site: &Site) -> usize {
    site.count("/given") + site.count("/refused")
}

#[test]
fn clicks_on_their_way_do_not_allow() {
    let (site, desk) = played(&[]);
    // Regular clicks, slower than the first delay.
    desk.act(&["click", "--repeat", "5", "--delay", "700", "1"]);
    // A mouse that was there before the question, however long it waits.
    desk.act(&["sleep", "3", "click", "1"]);
    thread::sleep(GESTURE);
    assert!(is_asked(&desk));
    assert_eq!(answers(&site), 0);

    desk.allow();
    wait_until("the answer", || site.count("/given") == 1);
}

#[test]
fn keys_on_their_way_do_not_allow() {
    // The last click left the keyboard on the button in the page of the interface. The bars that Brume draws only give it
    // to a button that the user went to with the keyboard.
    for (interface, way) in [("--web", &[][..]), ("--native", &["Tab", "Tab", "Tab"])] {
        let (site, desk) = played(&[interface]);
        desk.act(&[
            "click", "1", "key", "--delay", "60", "Return", "space", "Return",
        ]);
        thread::sleep(Duration::from_millis(300));
        // Held down for longer than any delay.
        desk.act(&["keydown", "Return", "sleep", "3", "keyup", "Return"]);
        assert!(is_asked(&desk), "{interface}");
        assert_eq!(answers(&site), 0, "{interface}");

        // The wait starts when the last key has been seen, which can be late on a busy machine: a user who is told that it is
        // too soon answers again.
        way.iter().for_each(|key| desk.key(key));
        wait_until(interface, || {
            thread::sleep(2 * GESTURE);
            desk.key("Return");
            site.count("/given") == 1
        });
    }
}

/// WebKit can give a key to a page before the click that came first. `tests/interface/giving.mjs` chooses this order for the page
/// of the interface. The bars that Brume draws hear both from the system.
#[test]
fn a_key_just_after_a_click_does_not_allow() {
    let (site, desk) = played(&["--native"]);
    ["Tab", "Tab", "Tab"].iter().for_each(|key| desk.key(key));
    for turn in 0..4 {
        // Longer than any delay, so that only the click keeps the key from answering.
        let click = ["sleep", "1.8", "click", "1"];
        desk.act(&[&click[..], &["key", "--delay", "60", "Return"]].concat());
        assert_eq!(answers(&site), 0, "turn {turn}");
    }
    assert!(is_asked(&desk));
}

/// The page receives this click, and the question that Brume draws waits for its answer.
#[test]
fn a_click_beside_a_question_is_no_answer() {
    let (site, desk) = played(&["--native"]);
    let before = site.count("/clicked");
    desk.click(640, 650);
    wait_until("the click in the page", || {
        site.count("/clicked") == before + 1
    });
    thread::sleep(GESTURE);
    assert_eq!(answers(&site), 0);
    assert!(is_asked(&desk));
    desk.allow();
    wait_until("the answer", || site.count("/given") == 1);
    assert_eq!(site.count("/refused"), 0);
}

#[test]
fn a_quick_click_always_refuses() {
    let (site, desk) = played(&[]);
    let (x, y) = desk.allow_place();
    desk.click(x - 104, y);
    wait_until("the answer", || site.count("/refused") == 1);
    assert_eq!(site.count("/given"), 0);
}

/// Every answer that gives something to a page uses the same button. Some of these questions cannot be made to appear
/// here.
#[test]
fn every_answer_that_gives_waits() {
    const PROMPTS: &str = include_str!("../../ui/prompts.js");
    const NOTICES: &str = include_str!("../../ui/notices.js");
    const PROBLEM: &str = include_str!("../../ui/problem.js");
    const FILE_CHECK: &str = include_str!("../../ui/filecheck.js");
    const VAULT: &str = include_str!("../../ui/vault.js");
    for (text, label) in [
        (PROMPTS, "t(\"ask.allow\")"),
        (PROMPTS, "t(\"outside.open\")"),
        (NOTICES, "t(\"sealed.allow\")"),
        (NOTICES, "t(\"popup.open\")"),
        (PROBLEM, "t(\"http.continue\")"),
        (PROBLEM, "t(\"blocked.open\")"),
        (FILE_CHECK, "t(\"download.keep\")"),
        (VAULT, "[icon(\"key\"), name(login)]"),
    ] {
        assert!(text.contains(&format!("givingButton({label}, ")), "{label}");
        assert!(!text.contains(&format!(" button({label}, ")), "{label}");
    }
}
