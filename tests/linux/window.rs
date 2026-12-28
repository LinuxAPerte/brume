//! What surrounds the interface. This hidden screen has no compositor, like the light desktops.

use serde_json::json;

use crate::{
    desk::Desk,
    harness::wait_until,
    server::{Answer, Site},
};

const GREEN: [u8; 3] = [0, 170, 0];
const INK: [u8; 3] = [0x0a, 0x0b, 0x12];
const PAGE: &str =
    "<!doctype html><title>Green</title><style>html { background: rgb(0, 170, 0) }</style>";

#[test]
fn a_window_that_takes_the_whole_screen_has_no_border() {
    let site = Site::start(&[("/", Answer::Page(PAGE))]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    let reaches = |x, y| desk.pixels(GREEN).contains(&(x, y));
    wait_until("the page", || reaches(800, 400));
    // The page is a card: it ends 14 pixels before the window does.
    assert!(!reaches(1265, 400), "the border of a normal window");

    desk.click(1209, 29);
    wait_until("the page up to the edge", || reaches(1265, 400));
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

/// The engine of Ubuntu 22.04 stops when a page fills the screen: Brume does not let it, and stays open.
#[test]
fn a_page_that_asks_for_the_screen_leaves_brume_open() {
    const ASKING: &str = "<!doctype html><title>Film</title>
        <style>html { background: rgb(0, 170, 0) }</style>
        <script>
            onclick = () => {
                setTimeout(fetch, 2000, '/later');
                document.documentElement.requestFullscreen();
            };
        </script>";
    let site = Site::start(&[("/", Answer::Page(ASKING)), ("/later", Answer::Page(""))]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || desk.pixels(GREEN).contains(&(800, 400)));
    desk.click(700, 500);
    wait_until("the page after the question", || site.count("/later") == 1);
}

/// The page has the shadow of a card. It once hid the lower half of the bar of a bubble, and its button.
#[test]
fn the_shadow_of_the_page_does_not_hide_the_bar_of_a_bubble() {
    let site = Site::start(&[("/", Answer::Page(PAGE))]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || desk.pixels(GREEN).contains(&(800, 400)));
    let top = || desk.pixels(GREEN).iter().map(|&(_, y)| y).min();
    let alone = top().unwrap();
    desk.key("ctrl+shift+b");
    wait_until("the bar", || top().is_some_and(|top| top > alone + 40));
    // Its button goes further down than the shadow, which is 30 pixels wide.
    let top = top().unwrap();
    let is_under = |&&(x, y): &&(u32, u32)| x > 1000 && (top - 28..top - 2).contains(&y);
    wait_until("its button", || {
        desk.pixels(INK).iter().filter(is_under).count() > 60
    });
}
