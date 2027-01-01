//! What a page can do when the interface is not there yet, or not any more.

use std::thread;

use serde_json::json;

use crate::{
    PAPER,
    desk::{Desk, GESTURE},
    harness::wait_until,
    server::{Answer, Site},
};

const ASKING: &str = r"<!doctype html><title>Asking</title><script>
navigator.geolocation.getCurrentPosition(() => {}, () => fetch('/refused'));
setInterval(() => fetch('/tick').catch(() => {}), 100);
</script>";

const GREEN: &str = r"<!doctype html><title>Green</title><style>html { background: #00aa00 }</style><script>
setInterval(() => fetch('/tick').catch(() => {}), 100);
</script>";

/// The bars that Brume draws have no process: these tests keep the web interface, with `--web`.
/// The process of the interface is the one that does not stop the page.
fn interface(desk: &Desk, site: &Site) -> u32 {
    let found = desk.engine_processes().into_iter().find(|&process| {
        desk.signal("STOP", process);
        thread::sleep(GESTURE);
        let count = site.count("/tick");
        thread::sleep(GESTURE);
        let is_page = site.count("/tick") == count;
        desk.signal("CONT", process);
        !is_page
    });
    found.expect("the process of the interface")
}

#[test]
fn a_question_that_comes_before_the_interface_does_not_leave_the_page_alone_in_the_window() {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(ASKING)),
        ("/refused", text),
        ("/tick", text),
    ]);
    let desk = Desk::start_with(&["--web"], &json!({}), &site.url("/"));
    let is_asked = || desk.pixels(PAPER).len() > 30_000;
    wait_until("the question", is_asked);

    // At a slow start, the page can ask before the interface draws anything. It is the same when the interface opens again.
    desk.signal("KILL", interface(&desk, &site));
    wait_until("the end of the interface", || !is_asked());
    wait_until("the question again", is_asked);
    assert_eq!(site.count("/refused"), 0);
    // "Block": the bars are there, and can be used.
    let (x, y) = desk.allow_place();
    desk.click(x - 104, y);
    wait_until("the answer", || site.count("/refused") == 1);
    assert!(!is_asked());
}

/// Without its interface, Brume cannot tell who fills the screen. The page could draw a false address bar.
#[test]
fn a_page_does_not_get_the_whole_screen_without_the_interface() {
    let site = Site::start(&[("/", Answer::Page(GREEN)), ("/tick", Answer::Page(""))]);
    let desk = Desk::start_with(&["--web"], &json!({}), &site.url("/"));
    let top = || desk.pixels([0, 0xaa, 0]).first().map(|(_, y)| *y);
    // A thin border of the window stays around the page.
    let is_whole = || top().is_some_and(|y| y < 10);
    wait_until("the page", || top().is_some_and(|y| y > 40));
    thread::sleep(GESTURE);
    // Otherwise nothing would show that the key is received.
    desk.key("F11");
    wait_until("the whole screen", is_whole);
    desk.key("F11");
    wait_until("the bars", || top().is_some_and(|y| y > 40));

    // The next one is stopped before it draws anything.
    let known = desk.engine_processes();
    desk.signal("KILL", interface(&desk, &site));
    let mut next = None;
    wait_until("the next interface", || {
        let processes = desk.engine_processes();
        next = processes.into_iter().find(|one| !known.contains(one));
        next.is_some()
    });
    desk.signal("STOP", next.unwrap());
    thread::sleep(GESTURE);
    desk.key("F11");
    thread::sleep(GESTURE * 2);
    assert!(top().is_some_and(|y| y > 40), "{:?}", top());

    // Once it answers, the page has the whole screen.
    desk.signal("CONT", next.unwrap());
    wait_until("the whole screen again", is_whole);
}

/// The window is there before anything in it can have the keyboard.
fn the_shortcut_of_the_address_is_heard_as_soon_as_the_window_is_there(interface: &str) {
    let site = Site::start(&[
        (
            "/",
            Answer::Page(
                "<!doctype html><title>Listening</title><script>onkeydown = ({ key }) => fetch('/key?' + key)</script>",
            ),
        ),
        ("/key", Answer::Page("")),
        ("/typed", Answer::Page("")),
    ]);
    let desk = Desk::start_with(&[interface], &json!({}), &site.url("/"));
    wait_until("the window", || desk.windows() > 0);
    // Before that, the keys are for nobody.
    let search = ["search", "--onlyvisible", "--name", "Brume"];
    desk.act(&[&search[..], &["windowactivate", "--sync"]].concat());
    desk.key("ctrl+l");
    wait_until("the page", || site.count("/") == 1);
    // What is typed before the interface listens is lost.
    thread::sleep(GESTURE * 4);
    desk.write(&site.url("/typed"));
    desk.key("Return");
    wait_until("the address that was typed", || site.count("/typed") == 1);
    assert_eq!(site.count("/key?y"), 0, "the page has read the address");
}

#[test]
fn the_shortcut_of_the_address_is_heard_as_soon_as_the_window_of_the_page_is_there() {
    the_shortcut_of_the_address_is_heard_as_soon_as_the_window_is_there("--web");
}

#[test]
fn the_shortcut_of_the_address_is_heard_as_soon_as_the_window_of_the_drawn_bars_is_there() {
    the_shortcut_of_the_address_is_heard_as_soon_as_the_window_is_there("--native");
}

/// The page can be there first, with the keyboard. The shortcut of the address is then for an interface that is still on its way.
#[test]
fn an_address_typed_before_the_interface_listens_is_not_for_the_page() {
    const LISTENING: &str = r"<!doctype html><title>Listening</title><style>html { background: #00aa00 }</style><script>
setInterval(() => fetch('/tick').catch(() => {}), 100);
onkeydown = ({ key }) => fetch('/key?' + key);
</script>";
    let site = Site::start(&[
        ("/", Answer::Page(LISTENING)),
        ("/tick", Answer::Page("")),
        ("/key", Answer::Page("")),
        ("/typed", Answer::Page("")),
    ]);
    let desk = Desk::start_with(&["--web"], &json!({}), &site.url("/"));
    let is_shown = || desk.pixels([0, 0xaa, 0]).len() > 100_000;
    wait_until("the page", is_shown);
    thread::sleep(GESTURE);
    let known = desk.engine_processes();
    desk.signal("KILL", interface(&desk, &site));
    let mut next = None;
    wait_until("the next interface", || {
        let processes = desk.engine_processes();
        next = processes.into_iter().find(|one| !known.contains(one));
        next.is_some()
    });
    desk.signal("STOP", next.unwrap());
    thread::sleep(GESTURE);
    desk.key("ctrl+l");
    let address = site.url("/typed");
    let (early, late) = address.split_at("http://127".len());
    desk.write(early);
    thread::sleep(GESTURE);
    assert_eq!(site.count("/key?h"), 0, "the page has read the address");

    // Once it answers, the address has what Brume kept, and takes the rest.
    desk.signal("CONT", next.unwrap());
    thread::sleep(GESTURE * 8);
    desk.write(late);
    thread::sleep(GESTURE);
    assert_eq!(site.count("/key?y"), 0, "the page has read the address");
    desk.key("Return");
    wait_until("the address that was typed", || site.count("/typed") == 1);
}
