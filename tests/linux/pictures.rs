//! The picture of a page whose view was closed, see decision 57.

use std::{
    thread,
    time::{Duration, Instant},
};

use serde_json::json;

use crate::{
    desk::{Desk, GESTURE},
    harness::wait_until,
    server::{Answer, Site},
};

/// The top of the page has a color, and the rest another one, which changes when the page is opened again with what it
/// kept for its tab. It speaks to the site as long as it is there.
const PAGE: &str = r"<!doctype html><title>Page</title><body style='margin: 0'>
<div style='height: 2000px; background: #405060'></div>
<div id=rest style='height: 4000px; background: #2a9d3f'></div><script>
if (sessionStorage.seen) rest.style.background = '#9d2a8c';
sessionStorage.seen = 1;
setInterval(() => fetch('/alive'), 200);
</script>";

const TOP: [u8; 3] = [0x40, 0x50, 0x60];
const REST: [u8; 3] = [0x2a, 0x9d, 0x3f];
const REST_AGAIN: [u8; 3] = [0x9d, 0x2a, 0x8c];
/// A page that is not shown still speaks every second.
const SILENCE: Duration = Duration::from_secs(4);
/// More than half of the page.
const LARGE: usize = 400_000;

#[test]
fn a_closed_page_leaves_its_picture_where_the_user_was() {
    let site = Site::start(&[("/", Answer::HeldPage(PAGE)), ("/alive", Answer::Page(""))]);
    site.mend(true);
    let desk = Desk::start_with(&["--sleep-after", "1,1,1"], &json!({}), &site.url("/"));
    wait_until("the page", || desk.pixels_near(TOP) > LARGE);
    thread::sleep(GESTURE);
    desk.turn_wheel(30);
    wait_until("the rest of the page", || desk.pixels_near(REST) > LARGE);

    desk.key("ctrl+t");
    let mut last = (site.count("/alive"), Instant::now());
    wait_until("the end of the view", || {
        let count = site.count("/alive");
        if count != last.0 {
            last = (count, Instant::now());
        }
        last.1.elapsed() > SILENCE
    });
    assert_eq!(desk.pixels_near(REST), 0);

    // The site does not answer: only the picture can be there.
    site.mend(false);
    desk.key("ctrl+1");
    wait_until("the picture", || desk.pixels_near(REST) > LARGE);
    wait_until("the page asked again", || site.count("/") == 2);
    assert!(desk.pixels_near(REST) > LARGE);
    site.mend(true);
    wait_until("the page at its place", || {
        desk.pixels_near(REST_AGAIN) > LARGE
    });
    assert_eq!(desk.pixels_near(REST), 0);
}
