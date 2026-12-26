//! What surrounds the interface. This hidden screen has no compositor, like the light desktops.

use serde_json::json;

use crate::{
    desk::Desk,
    harness::wait_until,
    server::{Answer, Site},
};

const GREEN: [u8; 3] = [0, 170, 0];
const PAGE: &str =
    "<!doctype html><title>Green</title><style>html { background: rgb(0, 170, 0) }</style>";

#[test]
fn a_window_that_takes_the_whole_screen_has_no_border() {
    let site = Site::start(&[("/", Answer::Page(PAGE))]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    let reaches = |x, y| desk.pixels(GREEN).contains(&(x, y));
    wait_until("the page", || reaches(800, 400));
    assert!(!reaches(1279, 400), "the border of a normal window");

    desk.click(1209, 29);
    wait_until("the page up to the edge", || reaches(1279, 400));
    desk.key("F11");
    // The pointer is drawn over it, but a border of one pixel on one side would hide more.
    wait_until("the page on the whole screen", || {
        1280 * 800 - desk.pixels(GREEN).len() < 24 * 24
    });
}

/// Two pages were open before the message: the first one must not come back in the place of the second.
#[test]
fn a_file_brings_back_the_page_behind_a_message() {
    let site = Site::start(&[
        (
            "/first",
            Answer::Page("<!doctype html><title>First</title>"),
        ),
        ("/green", Answer::Page(PAGE)),
        ("/file.txt", Answer::File),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/first"));
    wait_until("the first page", || site.count("/first") > 0);
    let is_green = || desk.pixels(GREEN).len() > 100_000;
    let open = |address: &str| {
        desk.key("ctrl+l");
        desk.write(address);
        desk.key("Return");
    };
    open(&site.url("/green"));
    wait_until("the page", is_green);
    // Nobody answers there, and Brume first tries the encrypted version.
    open("http://site.test/");
    wait_until("the message", || !is_green());
    open(&site.url("/file.txt"));
    wait_until("the file", || desk.has_received("file.txt"));
    wait_until("the page again", is_green);
}
