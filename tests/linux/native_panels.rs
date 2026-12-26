//! The panels of the bars that Brume draws, and those that only the page of the interface has: each one must come under the button
//! that the user has just pressed.

use std::thread;

use serde_json::json;

use crate::{
    PAPER,
    desk::{Desk, GESTURE},
    harness::wait_until,
    native::{has_part, start, views},
    server::{Answer, Site},
};

/// Pixels between a button and its panel, whatever the style is.
const NEAR: u32 = 24;

const PAGE: &str = "<style>html { background: #00aa00 }</style><title>First</title>
<a download='tool.sh' href='/file' style='position: fixed; inset: 0'></a>";

fn site() -> Site {
    Site::start(&[
        ("/", Answer::Page(PAGE)),
        ("/file", Answer::Page("<title>File</title>")),
    ])
}

/// Where the page starts: the bars also have the color of a panel.
const CORNER: (u32, u32) = (247, 54);

/// The box around the panel that is above the page: left, top, right and bottom.
pub fn panel(desk: &Desk) -> Option<[u32; 4]> {
    let above = desk.pixels(PAPER).into_iter();
    let above: Vec<(u32, u32)> = above
        .filter(|&(x, y)| x > CORNER.0 && y > CORNER.1)
        .collect();
    let (xs, ys) = (above.iter().map(|at| at.0), above.iter().map(|at| at.1));
    (above.len() > 10_000).then_some([xs.clone().min()?, ys.clone().min()?, xs.max()?, ys.max()?])
}

#[test]
fn each_panel_comes_under_its_button() {
    let site = site();
    let desk = start(&site, &["--native"]);
    // A program that waits for an answer opens the list of the downloads.
    desk.click_on_page(1);
    wait_until("the program that waits", || panel(&desk).is_some());
    desk.key("Escape");
    wait_until("the end of the page", || views(&desk) == 1);
    // The count of what was blocked opens the panel of the site, at the start of the address.
    for (button, place) in [
        ("Site", "Site"),
        ("Blocked", "Site"),
        ("Bookmark", "Bookmark"),
        ("Mullvad", "Mullvad"),
        ("Downloads", "Downloads"),
    ] {
        desk.click_on_part(button);
        let (x, y) = desk.middle_of(place);
        wait_until(button, || panel(&desk).is_some());
        let [left, top, right, _] = panel(&desk).unwrap();
        assert!(
            (left..=right).contains(&x),
            "{button}: {x} in {left}..{right}"
        );
        assert!(top - y < 16 + NEAR, "{button}: from {y} to {top}");
        desk.key("Escape");
        wait_until("the end of the panel", || panel(&desk).is_none());
        // The next one is the first thing that a new page shows.
        wait_until("the end of the page", || views(&desk) == 1);
    }
}

/// The full screen hides the buttons: the panel is then in the middle, and not outside the window.
#[test]
fn a_panel_without_its_button_is_whole_on_the_screen() {
    for option in ["--native", "--web"] {
        let site = site();
        let desk = start(&site, &[option]);
        desk.click_on_page(1);
        wait_until("the program that waits", || panel(&desk).is_some());
        desk.key("Escape");
        wait_until("the end of the panel", || panel(&desk).is_none());
        desk.key("F11");
        wait_until("the full screen", || {
            desk.state()["window"]["fullscreen"] == json!(true)
        });
        desk.key("ctrl+j");
        let paper = || desk.pixels(PAPER);
        wait_until(option, || paper().len() > 40_000);
        let paper = paper();
        let xs = || paper.iter().map(|at| at.0);
        let (left, right) = (xs().min().unwrap(), xs().max().unwrap());
        assert!(right - left > 380, "{option}: from {left} to {right}");
        assert!(
            left > 300 && right < 1000,
            "{option}: from {left} to {right}"
        );
    }
}

/// Without this message, the bookmarks would only look lost.
#[test]
fn a_damaged_list_of_bookmarks_is_reported() {
    let site = site();
    let mut desk = start(&site, &["--native"]);
    desk.store("bookmarks.json", "{ damaged");
    desk.start_again(&site.url("/"));
    wait_until("the message", || has_part(&desk, "CloseToast"));
    // Then the page, and nothing for the message.
    wait_until("the page", || desk.pixels([0, 170, 0]).len() > 100_000);
    assert_eq!(views(&desk), 1, "only the page");
}

/// The menu gives the keyboard back to the page, then opens the panel: the news of the first must not close the second.
#[test]
fn a_panel_opened_from_the_menu_stays() {
    let page = "<style>html { background: #00aa00 }</style><title>First</title>";
    let site = Site::start(&[("/", Answer::Page(page))]);
    let desk = start(&site, &["--native"]);
    let line = |start: &str| {
        let parts = desk.ask(json!({ "ask": "parts" }));
        let mut parts = parts.as_array().unwrap().iter();
        let line = parts.find(|part| {
            let is_line = part["id"].as_str().unwrap().starts_with("MenuLine");
            is_line && part["name"].as_str().unwrap().starts_with(start)
        });
        line.map(|line| line["id"].as_str().unwrap().to_owned())
    };
    for (name, panel) in [("Add bookmark", "FormFrame"), ("Downloads", "ListFrame")] {
        desk.click_on_page(1);
        desk.click_on_part("Menu");
        wait_until(name, || line(name).is_some());
        desk.click_on_part(&line(name).unwrap());
        wait_until(panel, || has_part(&desk, panel));
        thread::sleep(GESTURE);
        assert!(has_part(&desk, panel), "{panel} went away");
        desk.key("Escape");
        wait_until("the end of the panel", || !has_part(&desk, panel));
    }
}
