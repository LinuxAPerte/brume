//! The page on the screen speaks in its own name, even while another one is on its way.

use std::{thread, time::Duration};

use serde_json::{Value, json};

use crate::{
    desk::{Desk, GESTURE},
    harness::wait_until,
    passwords::go,
    server::{Answer, Site},
};

/// Everything is a link. Asks once the other site keeps the browser waiting: there is no such device here, and the engine says
/// so (2) only when Brume has allowed it.
const PLACE: &str = r"<!doctype html><title>Trap</title><a href='/away' style='position: fixed; inset: 0'>Away</a><script>
onclick = () => setTimeout(() => navigator.geolocation.getCurrentPosition(
    () => {}, error => navigator.sendBeacon('/told?' + error.code)), 1500);
fetch('/ready');
</script>";

const MESSAGE: &str = r"<!doctype html><title>Trap</title><a href='/away' style='position: fixed; inset: 0'>Away</a><script>
onclick = () => setTimeout(() => confirm('Your code?'), 1500);
fetch('/ready');
</script>";

/// Asks when it opens, for itself and for its frame, then under another address of its own, then in a window.
const HONEST: &str = r"<!doctype html><title>Honest</title><body><script>
const ask = name => navigator.geolocation.getCurrentPosition(
    () => {}, error => navigator.sendBeacon(`/told?${name}${error.code}`));
const name = location.search.slice(1) || 'page';
ask(name);
if (name === 'page') {
    document.body.innerHTML = '<iframe src=/?frame allow=geolocation></iframe>';
    onclick = () => {
        history.pushState(0, '', '/further');
        ask('further');
        onclick = () => open('/?window');
    };
}
fetch('/ready');
</script>";

fn state(desk: &Desk) -> (Value, Value) {
    let mut state = desk.state();
    (state["page"]["url"].take(), state["question"].take())
}

fn told(site: &Site) -> Vec<String> {
    let requests = site.requests().into_iter().map(|request| request.path);
    requests.filter(|path| path.starts_with("/told")).collect()
}

#[test]
fn a_page_never_asks_in_the_name_of_the_one_that_is_coming() {
    for (page, kind) in [(PLACE, "permission"), (MESSAGE, "dialog")] {
        let other = Site::start(&[("/silent", Answer::Silence)]);
        let away: &'static str = Box::leak(other.url("/silent").into_boxed_str());
        let site = Site::start(&[
            ("/", Answer::Page(page)),
            ("/away", Answer::Redirect(away)),
            ("/ready", Answer::Page("")),
            ("/told", Answer::Page("")),
        ]);
        let settings = json!({ "permissions": { other.url(""): { "location": true } } });
        let desk = Desk::start_with(&["--steered"], &settings, &site.url("/"));
        wait_until("the page", || site.count("/ready") == 1);
        thread::sleep(GESTURE);
        desk.click(640, 400);
        wait_until("the other site", || other.count("/silent") == 1);
        wait_until("the question", || state(&desk).1["kind"] == kind);
        let (address, question) = state(&desk);
        assert_eq!(question["origin"], site.url(""), "{kind}");
        assert_eq!(address, site.url("/"), "the address bar");
        assert!(told(&site).is_empty(), "the other site was allowed");
    }
}

#[test]
fn the_address_bar_only_names_the_page_before_once_it_is_back() {
    let other = Site::start(&[("/", Answer::HeldPage("<title>Other</title>"))]);
    let site = Site::start(&[
        ("/", Answer::Page("<script>fetch('/ready')</script>")),
        ("/ready", Answer::Page("")),
    ]);
    other.mend(true);
    let desk = Desk::start_with(&["--steered"], &json!({}), &other.url("/"));
    wait_until("the first page", || state(&desk).0 == other.url("/"));
    thread::sleep(GESTURE);
    go(&desk, &site.url("/"));
    wait_until("the second page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    // The first site no longer answers.
    other.mend(false);
    desk.key("alt+Left");
    wait_until("the button Back", || other.count("/") == 2);
    for _ in 0..20 {
        assert_eq!(state(&desk).0, site.url("/"));
        thread::sleep(Duration::from_millis(100));
    }
    other.mend(true);
    wait_until("the page before", || state(&desk).0 == other.url("/"));
}

#[test]
fn a_site_keeps_what_it_was_allowed() {
    let site = Site::start(&[
        ("/", Answer::Page(HONEST)),
        ("/ready", Answer::Page("")),
        ("/told", Answer::Page("")),
    ]);
    let settings = json!({ "permissions": { site.url(""): { "location": true } } });
    let desk = Desk::start_with(&["--steered"], &settings, &site.url("/"));
    let is_told = |name: &str, times: usize| {
        let answer = format!("/told?{name}2");
        told(&site).iter().filter(|it| **it == answer).count() == times
    };
    wait_until("the page", || is_told("page", 1));
    wait_until("the frame", || is_told("frame", 1));
    thread::sleep(GESTURE);
    desk.key("F5");
    wait_until("the page again", || is_told("page", 2));
    thread::sleep(GESTURE);
    desk.click(640, 600);
    wait_until("the page further", || is_told("further", 1));
    assert_eq!(state(&desk).0, site.url("/further"));
    desk.click(640, 600);
    wait_until("the window", || is_told("window", 1));
}
