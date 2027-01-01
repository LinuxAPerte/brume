//! Starts the real program on a hidden screen and checks that a bubble keeps what the user gives it. The same
//! gestures are first made in an ordinary tab, where the text does leave: otherwise a test would prove nothing.
#![cfg(target_os = "linux")]

mod capture;
mod closing;
mod desk;
mod downloads;
mod extension_pages;
mod extensions;
mod fields;
mod forms;
mod frames;
mod gestures;
mod giving;
#[allow(dead_code)]
#[path = "../browser/harness/waiting.rs"]
mod harness;
mod keyboard;
mod leaks;
mod leaving;
mod links;
mod memory;
mod menu;
mod native;
mod native_bookmark;
mod native_downloads;
mod native_keyboard;
mod native_menu;
mod native_mullvad;
mod native_palette;
mod native_panels;
mod native_site;
mod native_theft;
mod origins;
mod packages;
mod palette;
mod passwords;
mod pictures;
mod popups;
mod questions;
mod reopening;
mod rest;
mod scripts;
mod second_start;
#[allow(dead_code)]
#[path = "../browser/server.rs"]
mod server;
mod staying;
#[path = "../browser/harness/used.rs"]
mod used;
#[allow(dead_code)]
#[path = "../browser/ways/mod.rs"]
mod ways;
mod window;
mod withheld;

use std::thread;

use serde_json::{Value, json};

use desk::{Desk, GESTURE};
use harness::{wait_for, wait_until};
use server::{Answer, Site};

const SECRET: &str = "lamp4821";

/// Colors of the panels and of their main button.
const PAPER: [u8; 3] = [0xfa, 0xfb, 0xfd];
const LAMP: [u8; 3] = [0x1f, 0x3d, 0xf0];

/// Asks something at the first click, then repeats the answer to the site.
const QUESTION: &str = r"<!doctype html><title>Question</title><body><script>
onclick = async () => {
    onclick = null;
    await fetch('/clicked');
    const text = prompt('Your name?');
    setInterval(() => fetch('/told?' + text).catch(() => {}), 100);
};
fetch('/ready');
</script>";

const CLIPBOARD: &str = r"<!doctype html><title>Clipboard</title><body><script>
const read = async () => {
    onclick = null;
    const text = await navigator.clipboard.readText();
    setInterval(() => fetch('/told?' + text).catch(() => {}), 100);
};
onclick = () => {
    onclick = read;
    fetch('/clicked');
};
fetch('/ready');
</script>";

/// Sends nothing, but writes what it receives in its own address.
const ADDRESS: &str = r"<!doctype html><title>Address</title>
<textarea style='position:fixed;inset:0' onclick='fetch(`/clicked`)'
    oninput='history.replaceState(0, ``, `?` + value)'></textarea>
<script>fetch('/ready')</script>";

const TICKING: &str = r"<!doctype html><title>Ticking</title><body><script>
setInterval(() => fetch('/tick').catch(() => {}), 100);
fetch('/ready');
</script>";

/// Only talks after a click, which leaves a bubble connected.
const TALKING: &str = r"<!doctype html><title>Talking</title><body><script>
onclick = () => {
    onclick = null;
    fetch('/clicked');
    setInterval(() => fetch('/tick').catch(() => {}), 100);
};
fetch('/ready');
</script>";

fn site(page: &'static str) -> Site {
    let text = Answer::Page("");
    Site::start(&[
        ("/", Answer::Page(page)),
        ("/ready", text),
        ("/clicked", text),
        ("/told", text),
        ("/tick", text),
    ])
}

/// Opens the page of the site, in a bubble or not, once it answers.
fn open(site: &Site, settings: &Value, in_bubble: bool) -> Desk {
    let desk = Desk::start(settings, &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    if in_bubble {
        desk.key("ctrl+shift+b");
        wait_until("the page in its bubble", || site.count("/ready") == 2);
        thread::sleep(GESTURE);
    }
    desk
}

fn click_on_page(site: &Site, desk: &Desk) {
    // The first click may only close the list of the address bar.
    wait_until("the click", || {
        desk.click(640, 400);
        site.count("/clicked") > 0
    });
}

fn has_secret(site: &Site) -> bool {
    let requests = site.requests();
    requests.iter().any(|request| request.path.contains(SECRET))
}

#[test]
fn the_answer_to_a_question_stays_in_a_bubble() {
    for in_bubble in [false, true] {
        let site = site(QUESTION);
        let desk = open(&site, &json!({}), in_bubble);
        click_on_page(&site, &desk);
        thread::sleep(GESTURE);
        desk.write(SECRET);
        desk.key("Return");
        assert_eq!(has_secret(&site), !in_bubble, "in a bubble: {in_bubble}");
    }
}

#[test]
fn the_clipboard_stays_in_a_bubble_even_when_it_was_allowed_before() {
    for in_bubble in [false, true] {
        let site = site(CLIPBOARD);
        let origin = site.url("");
        let settings = json!({ "permissions": { origin: { "clipboard": true } } });
        let desk = open(&site, &settings, false);
        desk.key("ctrl+l");
        desk.write(SECRET);
        desk.key("ctrl+a");
        desk.key("ctrl+c");
        desk.key("Escape");
        if in_bubble {
            desk.key("ctrl+shift+b");
            wait_until("the page in its bubble", || site.count("/ready") == 2);
            thread::sleep(GESTURE);
        }
        click_on_page(&site, &desk);
        // The first click told the site, the second one reads the clipboard.
        desk.click(640, 400);
        assert_eq!(has_secret(&site), !in_bubble, "in a bubble: {in_bubble}");
    }
}

#[test]
fn what_a_page_writes_in_its_address_stays_in_a_bubble() {
    for in_bubble in [false, true] {
        let site = site(ADDRESS);
        let desk = open(&site, &json!({}), in_bubble);
        click_on_page(&site, &desk);
        desk.write(SECRET);
        // The page is opened again, from the address of the tab.
        let count = site.count("/ready");
        desk.key("ctrl+shift+b");
        wait_until("another bubble", || site.count("/ready") > count);
        assert_eq!(has_secret(&site), !in_bubble, "in a bubble: {in_bubble}");
    }
}

#[test]
fn a_bubble_stops_going_out_directly_when_the_mullvad_mode_starts() {
    let site = site(TICKING);
    // Nothing listens there: what still arrives did not go through the proxy.
    let settings = json!({
        "proxyHost": "127.0.0.1",
        "proxyPort": 9,
        "barButtons": ["downloads", "mullvad"]
    });
    let desk = open(&site, &settings, true);
    wait_until("the bubble", || site.count("/tick") > 0);
    // The tunnel of the tool bar, then its switch. A click beside the panel closes it: each part has to be drawn before.
    desk.click(1022, 34);
    wait_until("the panel", || desk.pixels(PAPER).contains(&(1015, 100)));
    desk.click(995, 143);
    // Nothing answers: "Turn on anyway" is on the left of "Try again", the only thing there filled with the color of the lamp.
    let (x, y) = wait_for("the warning", || {
        let lamp = desk.pixels(LAMP);
        let is_whole = |row: &&[(u32, u32)]| row[69] == (row[0].0 + 69, row[0].1);
        let rows: Vec<_> = lamp
            .windows(70)
            .filter(is_whole)
            .map(|row| row[0])
            .collect();
        let is_filled = |&&(x, y): &&(u32, u32)| x > 640 && rows.contains(&(x, y + 4));
        rows.iter().find(is_filled).copied()
    });
    desk.click(x - 60, y + 15);
    wait_until("the mode", || desk.settings()["mullvad"] == true);
    thread::sleep(GESTURE * 2);
    site.forget();
    thread::sleep(GESTURE * 3);
    assert_eq!(site.requests(), []);
}

#[test]
fn the_tools_of_the_engine_cut_the_wire_of_a_bubble() {
    let site = site(TALKING);
    let desk = open(&site, &json!({}), true);
    click_on_page(&site, &desk);
    wait_until("the page of the bubble", || site.count("/tick") > 5);
    // What is typed in them acts on the page.
    desk.key("F12");
    thread::sleep(GESTURE);
    site.forget();
    thread::sleep(GESTURE);
    assert_eq!(site.requests(), []);
}
