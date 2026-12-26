//! What is typed once an address is asked for is not for the page that is still on the screen.

use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    desk::{Desk, GESTURE},
    harness::wait_until,
    leaving::STOP,
    passwords::go,
    server::{Answer, Site},
};

/// Tells each key that it receives. It works without a pause, until the site lets it go, as soon
/// as the user goes to the address bar for the second time.
const FROZEN: &str = r"<!doctype html><title>Frozen</title><body><script>
let isFirst = true;
onblur = () => {
    if (isFirst) return isFirst = false;
    setTimeout(() => {
        const request = new XMLHttpRequest();
        request.open('GET', '/work', false);
        // The engine can also give it up with the page.
        try { request.send(); } catch {}
        fetch('/awake');
    }, 100);
};
onkeydown = onkeyup = (event) => fetch(`/key?${event.type}-${event.key}`);
fetch('/ready');
</script>";

const LISTENER: &str = r"<!doctype html><title>Listener</title><body><p id='part'>Part</p><script>
onkeydown = onkeyup = (event) => {
    fetch(`/key?${event.type}-${event.key}`);
    if (event.key === 'q') onbeforeunload = (event) => event.preventDefault();
};
fetch('/ready');
</script>";

fn keys(site: &Site) -> Vec<String> {
    let paths = site.requests().into_iter().map(|request| request.path);
    paths.filter(|path| path.starts_with("/key")).collect()
}

fn reads(desk: &Desk, site: &Site, key: &str, when: &str) {
    wait_until(when, || {
        desk.key(key);
        keys(site).contains(&format!("/key?keyup-{key}"))
    });
}

#[test]
fn a_page_that_wakes_up_does_not_read_what_was_typed_for_the_next_one() {
    let text = Answer::Page("");
    for interface in ["--web", "--native"] {
        let site = Site::start(&[
            ("/", Answer::Page(FROZEN)),
            ("/ready", text),
            ("/work", Answer::HeldPage("")),
            ("/awake", text),
            ("/key", text),
        ]);
        let next = Site::start(&[("/bank", Answer::Silence)]);
        let desk = Desk::start_with(&[interface], &json!({}), &site.url("/"));
        wait_until("the page", || site.count("/ready") == 1);
        thread::sleep(GESTURE);
        desk.click(640, 450);
        reads(&desk, &site, "a", "the keys of an ordinary page");
        desk.key("ctrl+l");
        desk.key("Escape");
        desk.click(640, 450);
        reads(&desk, &site, "b", "the keys of the page after the bar");
        site.forget();
        go(&desk, &next.url_of("localhost", "/bank"));
        desk.write("secret");
        assert_eq!(site.count("/work"), 1, "{interface}");
        site.mend(true);
        wait_until("the page to wake up", || site.count("/awake") == 1);
        desk.write("secret");
        thread::sleep(Duration::from_secs(1));
        let read = keys(&site).into_iter();
        // The user opened the address bar with this one.
        let read: Vec<_> = read.filter(|key| !key.ends_with("Control")).collect();
        assert_eq!(read, [""; 0], "{interface}");
        // The shortcuts of the browser still work.
        desk.key("ctrl+t");
        go(&desk, &site.url("/ready?tab"));
        wait_until("another tab", || {
            site.requests()
                .iter()
                .any(|request| request.path == "/ready?tab")
        });
    }
}

/// The page is still there, and its address is shown again.
#[test]
fn a_page_that_stays_hears_the_keyboard_again() {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(LISTENER)),
        ("/ready", text),
        ("/key", text),
    ]);
    let others = [
        ("/file", Answer::File),
        ("/nothing", Answer::Reply("204 No Content", "")),
        ("/slow", Answer::Silence),
        ("/letter", Answer::Redirect("mailto:somebody@example.com")),
    ];
    let other = Site::start(&others);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    let check = |when: &str| {
        site.forget();
        reads(&desk, &site, "a", when);
        assert_eq!(site.count("/ready"), 0, "{when}: opened again");
    };
    for (path, _) in others {
        go(&desk, &other.url_of("localhost", path));
        wait_until(path, || other.count(path) == 1);
        thread::sleep(GESTURE);
        match path {
            "/slow" => desk.click(STOP.0, STOP.1),
            // Another program may be there for it.
            "/letter" => desk.key("Escape"),
            _ => {}
        }
        desk.click(640, 450);
        check(path);
    }
    go(&desk, &site.url("/#part"));
    check("a part of the page");
    reads(&desk, &site, "q", "the key that makes the page ask");
    go(&desk, &other.url("/slow"));
    thread::sleep(GESTURE);
    desk.key("Escape");
    check("the question of the page");
}
