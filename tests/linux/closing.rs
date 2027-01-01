//! Closing the window with a text that was started asks first, and never without one.

use std::thread;

use serde_json::json;

use crate::{
    desk::{Desk, GESTURE},
    harness::wait_until,
    server::{Answer, Site},
};

const FORM: &str = "<!doctype html><title>Form</title><style>textarea { position: fixed; inset: 0; width: 100% }</style>
<textarea oninput=\"fetch('/typed')\"></textarea><script>fetch('/ready')</script>";

#[test]
fn a_text_that_was_started_is_not_lost_without_a_question() {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(FORM)),
        ("/ready", text),
        ("/typed", text),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    desk.click(700, 500);
    desk.key("a");
    // Right behind the letter.
    desk.key("alt+F4");
    wait_until("the letter", || site.count("/typed") == 1);
    thread::sleep(GESTURE * 2);
    assert_eq!(desk.windows(), 1, "Brume is still there");
}

#[test]
fn nothing_is_asked_without_a_text() {
    let site = Site::start(&[("/", Answer::Page(FORM)), ("/ready", Answer::Page(""))]);
    // The second one is an error of the engine.
    for address in [&site.url("/"), "http://127.0.0.1:9/"] {
        let desk = Desk::start(&json!({}), address);
        wait_until("the window", || desk.windows() == 1);
        thread::sleep(GESTURE * 2);
        desk.key("alt+F4");
        wait_until("the window is closed", || desk.windows() == 0);
    }
}
