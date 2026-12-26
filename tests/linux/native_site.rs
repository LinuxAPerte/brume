//! The panel of the site that Brume draws itself, with the option `--native`.

use serde_json::json;

use crate::{
    desk::Desk,
    harness::wait_until,
    native::{has_part, start, views},
    server::{Answer, Site},
};

fn is_open(desk: &Desk) -> bool {
    has_part(desk, "SiteFrame")
}

/// The blocker is turned off for a site, then on again, and the page of the interface never comes.
#[test]
fn the_blocker_is_turned_off_for_a_site() {
    let page = "<style>html { background: #00aa00 }</style><title>First</title>";
    let site = Site::start(&[("/", Answer::Page(page))]);
    let desk = start(&site, &["--native"]);
    let loads = || {
        let requests = site.requests();
        requests
            .iter()
            .filter(|request| request.path == "/")
            .count()
    };
    let is_off = || desk.state()["page"]["blockerOff"] == true;
    assert_eq!((loads(), is_off()), (1, false));

    // With the mouse.
    desk.click_on_part("Site");
    wait_until("the panel", || is_open(&desk));
    desk.click_on_part("Choice(Blocker)");
    wait_until("the site without the blocker", || is_off() && loads() == 2);
    assert_eq!(desk.settings()["unblockedSites"], json!(["127.0.0.1"]));
    assert!(is_open(&desk), "it stays until it is closed");
    // `click_on_page` would click in the panel, which is above the page there.
    desk.click(1000, 650);
    wait_until("the end of the panel", || !is_open(&desk));

    // With the keyboard, which goes back to the page.
    desk.click_on_part("Site");
    wait_until("the panel again", || is_open(&desk));
    desk.key("Tab");
    desk.key("Return");
    wait_until("the site with the blocker", || !is_off() && loads() == 3);
    desk.key("Escape");
    wait_until("the end of the panel again", || !is_open(&desk));
    assert_eq!(views(&desk), 1, "only the page");
}
