//! A page that was only read gives its memory back, and comes back at the same place.

use serde_json::json;

use super::{DELAYS, select, site, wait_for_step, work::watch};
use crate::{
    harness::{devtools::Page as View, profile::Profile},
    server::{Answer::*, Site},
};

type Read = fn(&View);

/// What a reader does, and which nothing in the page can depend on.
const READINGS: [(&str, &str, Read); 7] = [
    ("Wheel", "", wheel),
    ("Down", "", |page| {
        key(page, "PageDown", 34);
        page.until("scrollY > 0");
    }),
    ("Command", "", |page| key(page, "Control", 17)),
    ("Opened", "<a href=/front id=link>x</a>", |page| {
        for (kind, buttons) in [("mousePressed", 4), ("mouseReleased", 0)] {
            let middle = json!({ "type": kind, "x": 12, "y": 12, "button": "middle",
                "buttons": buttons, "clickCount": 1 });
            page.call("Input.dispatchMouseEvent", middle);
        }
    }),
    (
        "Account",
        "<div style='display: none'><input type=password><input autocomplete=one-time-code></div>",
        wheel,
    ),
    (
        "Decor",
        "<video id=film src=/film muted loop></video>",
        watch,
    ),
    ("Asked", "<script>fetch('/front')</script>", wheel),
];

fn wheel(page: &View) {
    // The engine ignores the mouse until the page has been drawn once.
    page.eval(
        "new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(0))))",
    );
    let turn = json!({ "type": "mouseWheel", "x": 90, "y": 90, "deltaX": 0, "deltaY": 700 });
    page.call("Input.dispatchMouseEvent", turn);
    page.until("scrollY === 700");
}

fn key(page: &View, name: &str, number: u32) {
    for kind in ["rawKeyDown", "keyUp"] {
        let key =
            json!({ "type": kind, "key": name, "code": name, "windowsVirtualKeyCode": number });
        page.call("Input.dispatchKeyEvent", key);
    }
}

#[test]
fn a_page_that_was_only_read_is_closed() {
    let mut pages = READINGS
        .map(|(title, body, _)| {
            let page = format!("<title>{title}</title><body style='height: 9000px'>{body}");
            (format!("/{title}").leak() as &str, Page(page.leak()))
        })
        .to_vec();
    pages.extend([("/film", Clip), ("/front", Page("<title>Other</title>"))]);
    let pages = Site::start(&pages);
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&DELAYS);
    for (title, _, read) in &READINGS {
        read(&browser.open_tab(&pages.url(&format!("/{title}"))));
    }
    browser.open_tab(&site.url("/front"));
    for (title, ..) in &READINGS {
        wait_for_step(&browser, title, "closed");
    }
    select(&browser, "Wheel");
    let page = browser.loaded(&pages.url("/Wheel"));
    page.until("scrollY === 700");
    browser.close();
}
