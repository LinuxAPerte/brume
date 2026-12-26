//! Nothing reaches a tracker that the lists name, not even a connection.

use std::{thread, time::Duration};

use serde_json::json;

use super::{
    desk::{Desk, GESTURE},
    harness::wait_until,
    server::{Answer, Site},
    ways::{self, FILTER, Visit},
};

/// Time left to the start of the browser, then to the slowest ways.
const DELAY: Duration = Duration::from_secs(20);

fn visits_with(filter: &str) -> Vec<Visit> {
    let (doors, site) = ways::open();
    let desk = Desk::start_with_filters(filter, &json!({}), &site.url("/"));
    thread::sleep(DELAY);
    let visits = ways::visits(&doors);
    drop(desk);
    visits
}

#[test]
fn a_page_has_no_way_to_a_blocked_tracker() {
    // The same page reaches it when nothing stops it: otherwise the test would prove nothing.
    let free = visits_with("");
    println!("without the filter: {}", ways::names(&free).join(", "));
    println!("never tried: {}", ways::untried(&free).join(", "));
    assert!(free.len() > 15, "{free:?}");

    let blocked = visits_with(FILTER);
    println!("LEAKS: {}", ways::names(&blocked).join(", "));
    assert_eq!(ways::names(&blocked), [""; 0]);
}

/// The engine gives the address of the first page when the next one starts.
#[test]
fn a_site_without_blocker_does_not_free_the_one_that_it_leads_to() {
    const COVER: &str = "style='position: fixed; inset: 0'";
    let ways = [
        ("/link", format!("<a href='ADDRESS' {COVER}>There</a>")),
        (
            "/script",
            "<script>onclick = () => location = 'ADDRESS'</script>".into(),
        ),
        (
            "/form",
            format!("<form method=post action='ADDRESS'><button {COVER}>There</button></form>"),
        ),
        ("/redirect", format!("<a href='/moved' {COVER}>There</a>")),
    ];
    let text = Answer::Page("");
    let tracker = Site::start(&[("/tracker", text)]);
    let page = |body: &str, from: &str| {
        let address = tracker.url("/tracker");
        let page = format!(
            "<!doctype html><title>Page</title><body>{body}<img src='{address}?{from}'>
            <script>onload = () => fetch('/ready')</script>"
        );
        Answer::Page(page.leak())
    };
    let next = Site::start(&[
        ("/link", page("", "link")),
        ("/script", page("", "script")),
        ("/form", page("", "form")),
        ("/redirect", page("", "redirect")),
        ("/ready", text),
    ]);
    let mut answers = vec![
        ("/moved", Answer::Redirect(next.url("/redirect").leak())),
        ("/ready", text),
    ];
    for (path, way) in &ways {
        answers.push((path, page(&way.replace("ADDRESS", &next.url(path)), "free")));
    }
    let free = Site::start(&answers);
    let settings = json!({ "unblockedSites": ["localhost"] });
    let address = |path: &str| free.url_of("localhost", path);
    let desk = Desk::start_with_filters("/tracker?", &settings, &address(ways[0].0));
    for (count, (path, _)) in (1..).zip(&ways) {
        if count > 1 {
            desk.key("ctrl+l");
            desk.write(&address(path));
            desk.key("Return");
        }
        wait_until(path, || free.count("/ready") == count);
        thread::sleep(GESTURE);
        desk.click(760, 600);
        wait_until("the next page", || next.count("/ready") == count);
        thread::sleep(GESTURE);
    }
    // Otherwise nothing would stop it either, and the test would prove nothing.
    assert!(tracker.count("/tracker?free") > 0);
    let leaks = tracker.requests();
    let leaks: Vec<_> = leaks.iter().map(|request| &request.path).collect();
    assert!(
        leaks.iter().all(|path| *path == "/tracker?free"),
        "{leaks:?}"
    );
}
