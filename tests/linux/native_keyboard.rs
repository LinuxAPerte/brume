//! What the user writes in the bars that Brume draws stays there, whatever the page does meanwhile.

use std::thread;

use serde_json::json;

use crate::{
    desk::{Desk, GESTURE},
    harness::wait_until,
    native::{has_part, start, views},
    native_panels::panel,
    server::{Answer, PASSWORD, Site, USER},
};

/// Goes to a page that wants a password as soon as the site says so.
const PAGE: &str = "<style>html { background: #00aa00 }</style><title>First</title>
<script>fetch('/when').then(() => location = '/locked')</script>";

/// Sends a program as soon as the site says so.
const SENDER: &str = "<style>html { background: #00aa00 }</style><title>First</title>
<a download='tool.sh' href='/file'></a>
<script>fetch('/when').then(() => document.querySelector('a').click())</script>";

fn site(page: &'static str) -> Site {
    Site::start(&[
        ("/", Answer::Page(page)),
        ("/file", Answer::Page("<title>File</title>")),
        ("/when", Answer::HeldPage("")),
        (
            "/locked",
            Answer::Locked("<title>Opened</title><script>fetch('/opened')</script>", ""),
        ),
        ("/opened", Answer::Page("")),
        ("/typed", Answer::Page("<title>Before</title>")),
        ("/typed-first-second", Answer::Page("<title>Typed</title>")),
    ])
}

/// The question of the site.
fn asks(desk: &Desk) -> bool {
    has_part(desk, "Question")
}

/// Time for the page of the interface to come, and to take the keyboard if it could.
fn wait_for_nothing() {
    thread::sleep(GESTURE * 4);
}

#[test]
fn a_password_that_a_site_wants_waits_for_the_end_of_what_is_typed() {
    let site = site(PAGE);
    let desk = start(&site, &["--native"]);
    desk.key("ctrl+l");
    desk.write(&site.url("/typed-first"));
    site.mend(true);
    wait_until("the page that wants a password", || {
        site.count("/locked") > 0
    });
    wait_for_nothing();
    assert_eq!(views(&desk), 1, "nothing covers the bars");
    desk.write("-second");
    desk.key("Return");
    wait_until("the whole address", || {
        site.count("/typed-first-second") == 1
    });
}

/// Here the question is on its way when the user starts to write.
#[test]
fn a_password_on_its_way_waits_until_the_user_leaves_the_address() {
    let site = site(SENDER);
    let desk = start(&site, &["--native"]);
    desk.key("ctrl+l");
    desk.write(&site.url("/locked"));
    desk.quickly_press(&["Return", "ctrl+l"]);
    desk.write("notes");
    wait_for_nothing();
    desk.write("-more");
    assert!(!asks(&desk));
    // The first time, the address of the page comes back.
    desk.key("Escape");
    desk.key("Escape");
    wait_until("the question", || asks(&desk));
    thread::sleep(GESTURE);
    desk.write(USER);
    desk.key("Tab");
    desk.write(PASSWORD);
    desk.key("Return");
    wait_until("the page", || site.count("/opened") == 1);
}

/// The answer to a program can start it: a key that was for the bars must not be one.
#[test]
fn a_program_that_a_site_sends_does_not_interrupt_what_is_typed() {
    let site = site(SENDER);
    let desk = start(&site, &["--native"]);
    desk.key("ctrl+l");
    desk.write(&site.url("/typed-first"));
    site.mend(true);
    wait_until("the program", || {
        desk.state()["downloads"][0]["state"] == "dangerous"
    });
    wait_for_nothing();
    assert_eq!(views(&desk), 1, "nothing covers the bars");
    desk.write("-second");
    desk.key("Return");
    wait_until("the whole address", || {
        site.count("/typed-first-second") == 1
    });
    wait_for_nothing();
    assert_eq!(desk.state()["downloads"][0]["state"], "dangerous");
    desk.click_on_part("Downloads");
    wait_until("the question", || panel(&desk).is_some());
}

/// The palette is there at once, and the page of the interface takes a moment to come for the settings: what is typed for
/// them is not for the site.
#[test]
fn a_site_never_receives_what_is_typed_for_a_panel_on_its_way() {
    let site = Site::start(&[
        (
            "/",
            Answer::Page(
                "<style>html { background: #00aa00 }</style><title>First</title>
<script>onkeydown = event => event.ctrlKey || event.key === 'Control' || fetch('/heard')</script>",
            ),
        ),
        ("/heard", Answer::Page("")),
    ]);
    let desk = start(&site, &["--native"]);
    desk.click_on_page(1);
    desk.key("a");
    wait_until("the site hears the keys", || site.count("/heard") == 1);
    let write_after = |keys: &str| {
        let word = [keys, "s", "e", "c", "r", "e", "t"];
        desk.act(&[&["key", "--delay", "120"][..], &word].concat());
    };
    write_after("ctrl+k");
    // Only the line that searches for the whole word holds it.
    wait_until("the whole word in the palette", || {
        let parts = desk.ask(json!({ "ask": "parts" }));
        let mut parts = parts.as_array().unwrap().iter();
        parts.any(|part| part["name"].as_str().unwrap().starts_with("secret,"))
    });
    desk.key("Escape");
    assert_eq!((site.count("/heard"), views(&desk)), (1, 1));
    write_after("ctrl+comma");
    wait_until("the settings", || views(&desk) == 2);
    wait_for_nothing();
    assert_eq!(site.count("/heard"), 1);
}

/// Some time after its last use, the page of the interface goes away, unless the user writes in it: it can be slow to say so.
#[test]
fn the_page_of_the_interface_stays_while_the_user_writes_in_it() {
    let site = site(PAGE);
    let desk = start(&site, &["--native"]);
    let before = desk.engine_processes();
    desk.key("ctrl+l");
    // Nothing answers there.
    desk.write("http://127.0.0.1:1/");
    desk.key("Return");
    wait_until("the page that tells the error", || views(&desk) == 2);
    thread::sleep(GESTURE);
    let mut after = desk.engine_processes().into_iter();
    let interface = after.find(|process| !before.contains(process)).unwrap();
    desk.key("ctrl+l");
    desk.write(&site.url("/typed"));
    desk.key("Return");
    // It goes away five seconds after this.
    wait_until("the site", || {
        let page = &desk.state()["page"];
        page["url"] == site.url("/typed") && page["painted"] == true
    });
    desk.signal("STOP", interface);
    desk.key("ctrl+l");
    wait_for_nothing();
    desk.signal("CONT", interface);
    thread::sleep(GESTURE);
    desk.write(&site.url("/typed-first-second"));
    desk.key("Return");
    wait_until("the whole address", || {
        site.count("/typed-first-second") == 1
    });
    let ends = || views(&desk) == 1;
    wait_until("the end of the page of the interface", ends);
    // What was being written in the bars does not keep it either.
    desk.key("ctrl+l");
    desk.write("notes");
    desk.key("ctrl+comma");
    wait_until("the settings", || views(&desk) == 2);
    thread::sleep(GESTURE);
    desk.key("ctrl+w");
    wait_until("the end of the settings", ends);
}

/// The first screen is ready for typing, and another program in front does not end what is written.
#[test]
fn what_is_typed_goes_on_when_the_window_comes_back() {
    let site = site(PAGE);
    for address in [String::new(), site.url("/typed")] {
        let desk = Desk::start_with(&["--native", "--steered"], &json!({}), &address);
        let is_new_tab = address.is_empty();
        wait_until("the first screen", || {
            has_part(&desk, if is_new_tab { "Search" } else { "Address" })
        });
        thread::sleep(GESTURE);
        if !is_new_tab {
            desk.key("ctrl+l");
        }
        desk.write(&site.url("/typed-first"));
        wait_until("the list", || has_part(&desk, "Result(0)"));
        desk.leave_for_another_program();
        let before = site.count("/typed-first-second");
        desk.write("-second");
        desk.key("Return");
        wait_until("the whole address", || {
            site.count("/typed-first-second") == before + 1
        });
    }
}

/// A page opened by something else than what is typed, as from another program: the first screen, whose field had the
/// keyboard, goes away. In the full screen, the address bar does. Here the engine takes the keyboard by itself, and this also
/// worked without `leave_lost_field`: only `native/tests/typing.rs` and the tests on Windows fail without it.
#[test]
fn the_page_gets_the_keyboard_when_the_field_goes_away() {
    let page = "<style>html { background: #00aa00 }</style><title>First</title><script>
onkeydown = event => event.key === 'a' && fetch('/heard')
onclick = () => setTimeout(() => confirm('Sure?'), 1500)</script>";
    let site = Site::start(&[("/", Answer::Page(page)), ("/heard", Answer::Page(""))]);
    let desk = Desk::start_with(&["--native", "--steered"], &json!({}), "");
    wait_until("the first screen", || has_part(&desk, "Search"));
    desk.write("se");
    wait_until("the list", || has_part(&desk, "Result(0)"));
    desk.ask(json!({ "run": { "cmd": "navigate", "input": site.url("/") } }));
    wait_until("the page", || desk.state()["page"]["painted"] == true);
    wait_until("the page hears the keys", || {
        desk.key("a");
        site.count("/heard") > 0
    });

    desk.click_on_page(1);
    desk.key("ctrl+l");
    desk.key("F11");
    wait_until("the full screen", || {
        desk.state()["window"]["fullscreen"] == true
    });
    wait_until("the question", || has_part(&desk, "Question"));
}

/// The second time, X11 says that the first selection is gone.
#[test]
fn what_is_typed_replaces_an_address_opened_twice() {
    let site = site(PAGE);
    let desk = start(&site, &["--native"]);
    for word in ["one", "two", "three", "four"] {
        desk.key("ctrl+l");
        desk.key("ctrl+l");
        thread::sleep(GESTURE);
        desk.write(word);
        let parts = desk.ask(json!({ "ask": "parts" }));
        let mut parts = parts.as_array().unwrap().iter();
        let first = parts.find(|part| part["id"] == "Result(0)").unwrap();
        let name = first["name"].as_str().unwrap();
        assert!(name.starts_with(&format!("{word},")), "{name}");
        desk.key("Escape");
        desk.key("Escape");
    }
}
