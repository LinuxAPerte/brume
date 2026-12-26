//! What still reaches a tracker that the lists name, even with a connection alone.

use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    harness::{profile::Profile, wait_until},
    https::untrusted,
    server::{
        Answer::{Page, Script},
        Site,
    },
    vault::open_secure,
    ways::{self, Door, FILTER, Visit, hints},
};

/// Time left to the slowest ways, such as a worker or a page prepared in advance.
const DELAY: Duration = Duration::from_secs(8);

/// Ways that stay open, in the order of the page. `docs/network.md` tells the user the same.
/// One more is a leak to close. One less is good news to write down.
const OPEN: &[&str] = &[
    // No extension is told about them: these sockets belong to no frame.
    "shared-worker-socket",
    "service-worker-socket",
    // A call asks a server for the address of the user.
    "call-relay (connection)",
    "call (connection)",
];

fn visits_with(filter: &str) -> Vec<Visit> {
    let (doors, site) = ways::open();
    let profile = Profile::new(filter, json!({}));
    let browser = profile.start();
    // Without it, the setting that stops what is prepared in advance is missing.
    let has_setting = "typeof chrome.privacy?.network?.networkPredictionEnabled";
    println!("setting: {}", browser.blocker().eval(has_setting));
    browser.open(&site.url("/"));
    thread::sleep(DELAY);
    let visits = ways::visits(&doors);
    browser.close();
    visits
}

#[test]
fn a_page_has_no_other_way_to_a_blocked_tracker() {
    // The same page reaches it when nothing stops it: otherwise the test would prove nothing.
    let free = visits_with("");
    println!("without the filter: {}", ways::names(&free).join(", "));
    println!("never tried: {}", ways::untried(&free).join(", "));
    assert!(free.len() > 20, "{free:?}");

    let blocked = visits_with(FILTER);
    println!("LEAKS: {}", ways::names(&blocked).join(", "));
    assert_eq!(ways::names(&blocked), OPEN);
}

/// What the site says before its page, and what the engine itself sends to report on the page.
fn announced_with(filter: &str, blocker: bool) -> Vec<Visit> {
    let doors = ["hint-preload", "hint-preconnect", "report"].map(Door::open);
    let [preload, preconnect, report] = doors.each_ref().map(Door::address);
    let hints = vec![
        (
            "link",
            format!("<https://{preload}>; rel=preload; as=script"),
        ),
        ("link", format!("<https://{preconnect}>; rel=preconnect")),
    ];
    let policy = "img-src 'none'; report-to main".to_owned();
    let headers = vec![
        ("content-type", "text/html".to_owned()),
        ("reporting-endpoints", format!("main=\"https://{report}\"")),
        ("content-security-policy-report-only", policy),
    ];
    let page = "<!doctype html><title>Announced</title><img src='/image'>".to_owned();
    let port = hints::announce(&untrusted(), hints, headers, page);
    let plain = Site::start(&[("/empty", Page(""))]);
    let profile = Profile::new(filter, json!({ "blocker": blocker }));
    let browser = profile.start();
    open_secure(&browser, &plain, &format!("https://127.0.0.1:{port}/"));
    thread::sleep(DELAY);
    let visits = ways::visits(&doors);
    browser.close();
    visits
}

#[test]
fn a_site_sends_no_report_to_a_blocked_tracker() {
    // The rule about the reports has nothing to do with the filters. Only without the blocker does the report arrive,
    // and without this proof the rest of the test would prove nothing.
    let free = announced_with(FILTER, false);
    println!("without the blocker: {}", ways::names(&free).join(", "));
    assert!(free.iter().any(|visit| visit.name == "report"), "{free:?}");
    let mut blocked = announced_with(FILTER, true);
    println!("LEAKS: {}", ways::names(&blocked).join(", "));
    // The engine follows these hints at some visits only, and nothing stops them: `docs/network.md` says so.
    blocked.retain(|visit| !visit.name.starts_with("hint-"));
    assert_eq!(ways::names(&blocked), [""; 0]);
}

/// Pages use these workers for good reasons, such as one socket for all the tabs of a chat.
const HELPED: &str = r"<!doctype html><title>Helped</title><body><script>
const worker = new SharedWorker('/shared.js');
worker.port.onmessage = () => fetch('/shared-answered');
navigator.serviceWorker.register('/helper.js');
</script>";

const SHARED: &str = r"onconnect = async ({ ports: [port] }) => {
    await fetch('/shared-fetched');
    const socket = new WebSocket(`ws://live.localhost:${location.port}/shared-socket`);
    socket.onopen = () => port.postMessage('answer');
};";

const HELPER: &str = r"new WebSocket(`ws://live.localhost:${location.port}/helper-socket`);
oninstall = (event) => event.waitUntil(fetch('/helper-fetched'));";

#[test]
fn the_workers_of_a_site_still_reach_its_servers() {
    let site = Site::start(&[
        ("/", Page(HELPED)),
        ("/shared.js", Script(SHARED)),
        ("/helper.js", Script(HELPER)),
        ("/shared-fetched", Page("")),
        ("/helper-fetched", Page("")),
    ]);
    let profile = Profile::new(FILTER, json!({}));
    let browser = profile.start();
    browser.open(&site.url("/"));
    for path in [
        "/shared-fetched",
        "/shared-socket",
        "/shared-answered",
        "/helper-fetched",
        "/helper-socket",
    ] {
        wait_until(path, || site.count(path) > 0);
    }
    browser.close();
}
