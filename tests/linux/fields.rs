//! Every field of the interface takes what is typed on a real keyboard. One of them, the palette, once took nothing
//! under Linux, and the other tests did not see it.

use std::thread;

use serde_json::json;

use crate::{
    PAPER,
    desk::{Desk, GESTURE},
    harness::wait_until,
    server::{Answer, Site},
};

/// Tells the site what the search of the page selects.
const PAGE: &str = r"<!doctype html><title>Page</title><body><p>one lamp4821 two</p><script>
let last = '';
document.onselectionchange = () => {
    const text = getSelection().toString();
    if (text !== last) fetch('/selected?' + encodeURIComponent(last = text)).catch(() => {});
};
</script>";
const LOCKED: Answer = Answer::Locked(
    "<!doctype html><title>Opened</title><script>fetch('/unlocked')</script>",
    "<!doctype html><title>Refused</title>",
);

#[test]
fn every_field_takes_what_is_typed() {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(PAGE)),
        ("/address", text),
        ("/new-tab", text),
        ("/palette", text),
        ("/selected", text),
        ("/locked", LOCKED),
        ("/unlocked", text),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/") == 1);
    thread::sleep(GESTURE);

    desk.key("ctrl+f");
    desk.write("lamp4821");
    desk.key("Return");
    wait_until("the search in the page", || {
        site.count("/selected?lamp4821") > 0
    });
    desk.key("Escape");

    desk.key("ctrl+d");
    for (value, next) in [
        ("My page", "Tab"),
        ("https://kept.example/", "Tab"),
        ("Trips", "Return"),
    ] {
        desk.key("ctrl+a");
        desk.write(value);
        desk.key(next);
    }
    let bookmark = &desk.stored("bookmarks.json")["items"][0];
    assert_eq!(
        [&bookmark["title"], &bookmark["url"], &bookmark["folder"]],
        ["My page", "https://kept.example/", "Trips"]
    );

    for (keys, path) in [
        ("ctrl+l", "/address"),
        ("ctrl+t", "/new-tab"),
        ("ctrl+k", "/palette"),
    ] {
        desk.key(keys);
        desk.write(&site.url(path));
        desk.key("Return");
        wait_until(path, || site.count(path) == 1);
        thread::sleep(GESTURE);
    }

    desk.key("ctrl+l");
    desk.write(&site.url("/locked"));
    desk.key("Return");
    // The list under the address bar has the same color and can fill as many pixels, but it ends higher.
    wait_until("the question of the site", || {
        let paper = desk.pixels(PAPER).into_iter();
        paper.filter(|&(_, y)| y > 250).count() > 30_000
    });
    thread::sleep(GESTURE);
    desk.write("ada");
    desk.key("Tab");
    desk.write("lamp-4821-post");
    desk.key("Return");
    wait_until("the name and the password", || site.count("/unlocked") > 0);

    desk.key("ctrl+comma");
    thread::sleep(GESTURE);
    // The first page of the settings, from their title, then the card of a part, which gives it the keyboard.
    let part = |x: u32, y: u32, controls: u32| {
        desk.click(425, 115);
        thread::sleep(GESTURE);
        desk.click(x, y);
        thread::sleep(GESTURE);
        (0..controls).for_each(|_| desk.key("Tab"));
    };
    let fill = |value: &str, last: &str| {
        desk.write(value);
        desk.key(last);
    };
    part(480, 643, 2);
    fill("example.org", "Return");
    desk.key("Tab");
    fill("example.net", "Return");
    part(480, 735, 3);
    fill("example.com", "Return");
    part(775, 735, 3);
    fill("10.0.0.1", "Tab");
    fill("1081", "Return");
    let settings = desk.settings();
    let found = [
        "unblockedSites",
        "httpSites",
        "awakeSites",
        "proxyHost",
        "proxyPort",
    ]
    .map(|name| settings[name].clone());
    let typed = json!([
        ["example.org"],
        ["example.net"],
        ["example.com"],
        "10.0.0.1",
        1081
    ]);
    assert_eq!(json!(found), typed);
}
