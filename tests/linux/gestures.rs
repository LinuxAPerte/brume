//! What the engine of Linux leaves to Brume: a key, two buttons of the mouse and the end of a drop.

use std::thread;

use serde_json::{Value, json};

use crate::{
    desk::{Desk, GESTURE},
    harness::wait_until,
    server::{Answer, Site},
};

const STEERED: &[&str] = &["--steered", "--web", "--style", "simple"];

/// The link fills the top of the page.
const LINKS: &str = "<!doctype html><title>Links</title><body style='margin:0'>
<a href='/two' style='display:block;height:300px;font-size:40px'>two</a>";

fn open(site: &Site, settings: &Value, path: &str) -> Desk {
    let desk = Desk::start_with(STEERED, settings, &site.url(path));
    wait_until("the page", || site.count(path) == 1);
    thread::sleep(GESTURE * 3);
    desk
}

#[test]
fn a_key_opens_the_easy_reading() {
    let text = "Each autumn, a hundred people come back to measure the forest. ".repeat(20);
    let page = format!(
        "<!doctype html><title>Trees</title><article><h1>Trees</h1><p>{text}</p><p>{text}</p></article>"
    );
    let site = Site::start(&[("/", Answer::Page(Box::leak(page.into_boxed_str())))]);
    let desk = open(&site, &json!({}), "/");
    wait_until("an article", || desk.state()["page"]["readable"] == true);
    desk.key("F8");
    wait_until("the reading", || desk.state()["page"]["reading"] == true);
    desk.key("F8");
    wait_until("the page again", || {
        desk.state()["page"]["reading"] == false
    });
}

#[test]
fn the_buttons_on_the_side_of_the_mouse_go_back_and_forward() {
    let site = Site::start(&[("/", Answer::Page(LINKS)), ("/two", Answer::Page("two"))]);
    let desk = open(&site, &json!({}), "/");
    let is_at = |path: &str| desk.state()["page"]["url"] == site.url(path);
    desk.click_on_page(1);
    wait_until("the second page", || is_at("/two"));
    thread::sleep(GESTURE);
    desk.click_on_page(8);
    wait_until("the first page", || is_at("/"));
    thread::sleep(GESTURE);
    desk.click_on_page(9);
    wait_until("the second page again", || is_at("/two"));
}

#[test]
fn a_link_dropped_on_the_bookmarks_stays_there_and_nothing_stays_under_the_mouse() {
    let site = Site::start(&[("/", Answer::Page(LINKS)), ("/two", Answer::Page("two"))]);
    let desk = open(&site, &json!({ "bookmarksBar": "always" }), "/");
    let (x, y) = desk.on_page(500, 160);
    let (_, bar) = desk.on_page(0, 80);
    desk.drag((x, y), (x + 400, bar));
    wait_until("the bookmark", || {
        desk.state()["bookmarks"][0]["url"] == site.url("/two")
    });
    // The picture of the link has a black edge, and the bar has nothing black.
    desk.point(x, y + 300);
    let left = desk.pixels([0, 0, 0]).into_iter();
    let near = left.filter(|&(left, top)| left.abs_diff(x + 400) < 40 && top.abs_diff(bar) < 40);
    assert_eq!(near.count(), 0);
}
