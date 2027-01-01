//! Windows that a page opens by itself.

use std::thread;

use serde_json::json;

use crate::{
    desk::{Desk, GESTURE},
    harness::wait_until,
    server::{Answer, Site},
};

const PAGE: &str = "<!doctype html><title>Page</title><script>
const opened = open('/window');
fetch('/told?' + (opened === null));
</script>";

const LURE: &str = "<!doctype html><title>Page</title><script>
open('data:text/html,<body style=\"background:rgb(0,170,0)\">');
fetch('/ready');
</script>";

/// Color of the icon of a notice.
const SOFT: [u8; 3] = [0x4b, 0x52, 0x69];

/// Brume draws its first notice several seconds after the start of the page when the computer is busy.
fn wait_for_notice(desk: &Desk) {
    let is_icon = |&(x, y): &(u32, u32)| (260..284).contains(&x) && (66..90).contains(&y);
    wait_until("the notice", || desk.pixels(SOFT).iter().any(is_icon));
    thread::sleep(GESTURE);
}

#[test]
fn a_window_without_a_click_waits_for_the_answer_of_the_user() {
    let site = Site::start(&[
        ("/", Answer::Page(PAGE)),
        ("/told", Answer::Page("")),
        (
            "/window",
            Answer::Page("<!doctype html><title>Window</title>"),
        ),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/told?true") == 1);
    wait_for_notice(&desk);
    assert_eq!(site.count("/window"), 0);
    // A click that comes too soon after the pointer is ignored.
    desk.point(1180, 78);
    desk.click(1197, 78);
    wait_until("the window", || site.count("/window") == 1);
}

/// Brume opens the window itself, without the checks of the engine: a page could name a file of the computer.
#[test]
fn the_notice_opens_only_a_site() {
    let site = Site::start(&[("/", Answer::Page(LURE)), ("/ready", Answer::Page(""))]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    let is_open = || desk.pixels([0, 170, 0]).len() > 100_000;
    wait_until("the page", || site.count("/ready") == 1);
    wait_for_notice(&desk);
    // The second click is for a button that has just changed, and refuses the first one.
    for _ in 0..2 {
        desk.point(1180, 78);
        desk.click(1197, 78);
        thread::sleep(GESTURE);
        assert!(!is_open());
    }
}

/// Brume runs a script in each page, to know whether it has an article. The engine counts it as a click, and has to forget it
/// at once: the page only keeps `hasBeenActive`, which opens nothing.
#[test]
fn a_page_that_brume_looks_at_cannot_do_more() {
    let page = format!(
        "<!doctype html><title>Page</title><article><p>{}</p></article><script>
        fetch('/told?' + typeof navigator.userActivation);
        setInterval(() => navigator.userActivation.isActive && fetch('/clicked'), 5);
        const once = setInterval(() => navigator.userActivation.hasBeenActive && (clearInterval(once), open('/window')), 5);
        setTimeout(() => {{ open('/window'); fetch('/end') }}, 1500);
        </script>",
        "A hundred people come back each autumn to measure the forest. ".repeat(20)
    );
    let site = Site::start(&[
        ("/", Answer::Page(Box::leak(page.into_boxed_str()))),
        ("/told", Answer::Page("")),
        ("/clicked", Answer::Page("")),
        ("/window", Answer::Page("")),
        ("/end", Answer::Page("")),
    ]);
    let _desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the end of the page", || site.count("/end") == 1);
    thread::sleep(GESTURE);
    assert_eq!(site.count("/told?object"), 1);
    assert_eq!(site.count("/clicked"), 0);
    assert_eq!(site.count("/window"), 0);
}
