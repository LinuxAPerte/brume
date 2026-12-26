//! The commands of the menu opened by a right click on a page.

use std::thread;

use serde_json::json;

use crate::{
    SECRET,
    desk::{Desk, GESTURE},
    harness::wait_until,
    server::{Answer, Site},
};

/// Repeats to the site what is in its field. The page starts at (247, 55) on the screen.
const PAGE: &str = r"<!doctype html><title>Menu</title><style>body > * { position: fixed; left: 0; margin: 0 }</style>
<p style='top: 0; font: 40px monospace'>lamp4821</p>
<textarea style='top: 60px; width: 300px; height: 60px' oninput='fetch(`/typed?` + encodeURIComponent(value))'></textarea>
<a href='/notes' style='top: 140px; font: 40px monospace'>Notes</a>
<img src='/picture' style='top: 220px; width: 100px; height: 60px; background: teal'>
<script>fetch('/ready')</script>";

const WORD: (u32, u32) = (300, 80);
const FIELD: (u32, u32) = (400, 140);
const LINK: (u32, u32) = (300, 220);
const IMAGE: (u32, u32) = (300, 300);
/// The height of the bar of a bubble, which pushes its page down.
const BUBBLE_BAR: u32 = 54;

fn site() -> Site {
    let text = Answer::Page("");
    Site::start(&[
        ("/", Answer::Page(PAGE)),
        ("/ready", text),
        ("/typed", text),
        ("/notes", Answer::File),
        ("/picture", Answer::Image),
    ])
}

/// Opens the menu there and runs its command with this rank.
fn choose(desk: &Desk, (x, y): (u32, u32), rank: u32) {
    desk.click_on_the_right(x, y);
    thread::sleep(GESTURE);
    desk.click(x + 110, y + 26 + 32 * rank);
    thread::sleep(GESTURE);
}

#[test]
fn the_menu_of_a_page_copies_pastes_and_saves() {
    let site = site();
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    let paste = || {
        desk.click(FIELD.0, FIELD.1);
        desk.key("ctrl+a");
        desk.key("ctrl+v");
    };
    let typed = |text: &str, times: usize| {
        wait_until(&format!("{times} times {text:?}"), || {
            site.count(&format!("/typed?{text}")) == times
        });
    };

    desk.double_click(WORD.0, WORD.1);
    choose(&desk, WORD, 0);
    paste();
    typed(SECRET, 1);

    // Selects everything, cuts it and pastes it back.
    desk.key("End");
    choose(&desk, FIELD, 3);
    choose(&desk, FIELD, 0);
    typed("", 1);
    choose(&desk, FIELD, 2);
    typed(SECRET, 2);

    choose(&desk, IMAGE, 1);
    paste();
    let address = site.url("/picture");
    let address = address.replace(':', "%3A").replace('/', "%2F");
    typed(&address, 1);

    choose(&desk, LINK, 4);
    wait_until("the file of the link", || desk.received().len() == 1);
    choose(&desk, IMAGE, 2);
    wait_until("the image", || desk.received().len() == 2);
}

#[test]
fn the_menu_saves_nothing_once_the_wire_of_a_bubble_is_cut() {
    for is_cut in [false, true] {
        let site = site();
        let desk = crate::open(&site, &json!({}), true);
        if is_cut {
            desk.click(FIELD.0, FIELD.1 + BUBBLE_BAR);
            desk.write(SECRET);
        }
        choose(&desk, (LINK.0, LINK.1 + BUBBLE_BAR), 4);
        thread::sleep(GESTURE);
        assert_eq!(site.count("/notes") == 0, is_cut, "cut: {is_cut}");
    }
}
