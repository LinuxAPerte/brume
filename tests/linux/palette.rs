use std::thread;

use serde_json::json;

use crate::{
    desk::{Desk, GESTURE},
    harness::wait_until,
    server::{Answer, Site},
};

#[test]
fn the_palette_takes_what_is_typed() {
    let text = Answer::Page("");
    let site = Site::start(&[("/", text), ("/typed", text)]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/") == 1);
    thread::sleep(GESTURE);
    desk.key("ctrl+k");
    desk.write(&site.url("/typed"));
    desk.key("Return");
    wait_until("the address of the palette", || site.count("/typed") == 1);
}

/// A quick typist is already at the next letter when the browser starts to answer. What comes too early for a field may be lost,
/// but it is never for the page.
fn a_page_does_not_read_what_is_typed_right_behind_a_shortcut(interface: &str) {
    const LISTENING: &str = "<!doctype html><title>Listening</title><script>
onkeydown = ({ key }) => key.length > 1 || fetch('/key?' + key)
</script>";
    let site = Site::start(&[("/", Answer::Page(LISTENING)), ("/key", Answer::Page(""))]);
    let desk = Desk::start_with(&[interface], &json!({}), &site.url("/"));
    wait_until("the page", || site.count("/") == 1);
    thread::sleep(GESTURE);
    for (turn, shortcut) in ["ctrl+l", "ctrl+k", "ctrl+f", "ctrl+t"].iter().enumerate() {
        // Otherwise the page would hear nothing anyway.
        desk.click(700, 650);
        desk.key("a");
        wait_until("the page has the keyboard", || site.count("/key?a") > turn);
        desk.act(&["key", "--delay", "0", shortcut, "s", "e", "c", "r", "t"]);
        thread::sleep(GESTURE);
        for letter in ["s", "e", "c", "r", "t"] {
            let heard = site.count(&format!("/key?{letter}"));
            assert_eq!(heard, 0, "{letter} after {shortcut}");
        }
        let end = if *shortcut == "ctrl+t" {
            "ctrl+w"
        } else {
            "Escape"
        };
        desk.act(&["key", "--delay", "200", end, "Escape"]);
        thread::sleep(GESTURE / 2);
    }
}

#[test]
fn a_page_does_not_read_what_is_typed_right_behind_a_shortcut_of_the_page() {
    a_page_does_not_read_what_is_typed_right_behind_a_shortcut("--web");
}

#[test]
fn a_page_does_not_read_what_is_typed_right_behind_a_shortcut_of_the_drawn_bars() {
    a_page_does_not_read_what_is_typed_right_behind_a_shortcut("--native");
}
