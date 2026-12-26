//! A page hears the Ctrl of a shortcut, and guesses that the user is about to type in the bars: whatever it does then, it
//! reads nothing of it, nor does another page.

use std::thread;

use serde_json::{Value, json};

use crate::{
    desk::{Desk, GESTURE},
    harness::wait_until,
    native::start,
    server::{Answer, Site},
};

/// Tells the site each key that it hears.
macro_rules! listener {
    ($script:literal) => {
        Answer::Page(concat!(
            "<style>html { background: #00aa00 }</style><title>First</title><script>
            onkeydown = event => {
                fetch('/heard?' + event.key);
                if (event.key === 'Control') setTimeout(soon, 900);
            };
            setInterval(() => focus(), 50);
            fetch('/there');",
            $script,
            "</script>"
        ))
    };
}

const WORD: &str = "azertyuiopqsdfg";

fn site() -> Site {
    Site::start(&[
        ("/opens", listener!("soon = () => open('/second')")),
        (
            "/",
            listener!("soon = () => {}; onclick = () => open('/closes')"),
        ),
        ("/closes", listener!("soon = () => close()")),
        ("/second", listener!("soon = () => {}")),
        ("/there", Answer::Page("")),
        ("/heard", Answer::Page("")),
    ])
}

/// What the pages heard of the word.
fn stolen(site: &Site) -> String {
    let heard = |letter: &char| site.count(&format!("/heard?{letter}")) > 0;
    WORD.chars().filter(heard).collect()
}

/// Uses a shortcut, types the word slowly, or only once the page has done what it wanted.
fn type_after(desk: &Desk, shortcut: &str, is_late: bool) {
    desk.act(&["key", shortcut]);
    if is_late {
        thread::sleep(GESTURE);
    }
    desk.act(&["type", "--delay", "130", WORD]);
    thread::sleep(GESTURE);
}

fn text_of_field(desk: &Desk) -> String {
    part(desk, "Result(0)").map_or_else(String::new, |part| part["name"].as_str().unwrap().into())
}

fn part(desk: &Desk, id: &str) -> Option<Value> {
    let parts = desk.ask(json!({ "ask": "parts" }));
    let mut parts = parts.as_array().unwrap().iter();
    parts.find(|part| part["id"] == id).cloned()
}

/// Counts the pixels of the page where the user writes in the palette.
fn page_over_palette(desk: &Desk) -> usize {
    let field = part(desk, "Palette").unwrap();
    let area = [0, 1, 2, 3].map(|side| field["area"][side].as_u64().unwrap() as u32);
    let is_inside = |&(x, y): &(u32, u32)| {
        (area[0]..area[0] + area[2]).contains(&x) && (area[1]..area[1] + area[3]).contains(&y)
    };
    let page = desk.pixels([0, 0xaa, 0]);
    assert!(!page.is_empty(), "the page is on the screen");
    page.into_iter().filter(is_inside).count()
}

#[test]
fn a_page_that_opens_a_window_reads_nothing_of_what_is_typed() {
    for (shortcut, is_late) in [
        ("ctrl+l", false),
        ("ctrl+l", true),
        ("ctrl+k", false),
        ("ctrl+d", false),
        ("ctrl+f", false),
    ] {
        let site = site();
        let desk = Desk::start_with(&["--native", "--steered"], &json!({}), &site.url("/opens"));
        wait_until("the page", || site.count("/there") == 1);
        thread::sleep(GESTURE);
        desk.click_on_page(1);
        type_after(&desk, shortcut, is_late);
        assert_eq!(site.count("/second"), 1, "{shortcut}: the window is there");
        assert_eq!(stolen(&site), "", "{shortcut}, late: {is_late}");
        check_the_end(&desk, &site, shortcut);
    }
}

#[test]
fn a_page_that_closes_its_tab_gives_nothing_of_what_is_typed_to_another() {
    for (shortcut, is_late) in [("ctrl+l", false), ("ctrl+l", true), ("ctrl+d", false)] {
        let site = site();
        let desk = start(&site, &["--native"]);
        desk.click_on_page(1);
        wait_until("the page that closes", || site.count("/there") == 2);
        thread::sleep(GESTURE);
        type_after(&desk, shortcut, is_late);
        let is_alone = || desk.state()["page"]["url"] == site.url("/");
        assert!(is_alone(), "{shortcut}: the tab is closed");
        assert_eq!(stolen(&site), "", "{shortcut}, late: {is_late}");
        check_the_end(&desk, &site, shortcut);
    }
}

/// The address and the palette still hold the whole word. Otherwise the keyboard waits, and Escape gives it to the page.
fn check_the_end(desk: &Desk, site: &Site, shortcut: &str) {
    let is_kept = matches!(shortcut, "ctrl+l" | "ctrl+k");
    if is_kept {
        let text = text_of_field(desk);
        assert!(text.starts_with(WORD), "{shortcut}: {text}");
        if shortcut == "ctrl+k" {
            let hidden = page_over_palette(desk);
            assert_eq!(hidden, 0, "the page hides the text");
        }
        desk.key("Escape");
    }
    desk.key("Escape");
    desk.key("a");
    wait_until("the page hears the user again", || stolen(site) == "a");
}

/// The page behind asks for a word as soon as the tab is gone: the end of the password would go in its field, and Enter would
/// give it.
#[test]
fn a_page_does_not_ask_for_the_end_of_a_password() {
    let site = Site::start(&[
        (
            "/",
            Answer::Page(
                "<style>html { background: #00aa00 }</style><script>
                onclick = () => {
                    onclick = null;
                    const tab = open('/asks');
                    const wait = setInterval(() => {
                        if (!tab.closed) return;
                        clearInterval(wait);
                        fetch('/given?' + prompt('A word?'));
                    }, 20);
                };
                </script>",
            ),
        ),
        (
            "/asks",
            Answer::Page("<script>fetch('/locked'); setTimeout(close, 4500)</script>"),
        ),
        ("/locked", Answer::Locked("", "")),
        ("/given", Answer::Page("")),
    ]);
    let desk = start(&site, &["--native"]);
    desk.click_on_page(1);
    wait_until("the question of the site", || {
        part(&desk, "Password").is_some()
    });
    // Between a name and its password.
    desk.act(&["type", "--delay", "400", WORD]);
    thread::sleep(GESTURE * 3);
    desk.key("Tab");
    desk.act(&["type", "--delay", "50", WORD]);
    assert!(part(&desk, "Password").is_none(), "the tab is closed");
    assert!(part(&desk, "Written").is_some(), "the page asks for a word");
    desk.key("Return");
    thread::sleep(GESTURE);
    assert!(part(&desk, "Written").is_some(), "Enter answers nothing");

    // The user can still answer.
    let area = part(&desk, "Written").unwrap()["area"].clone();
    let [left, top, width, height] = [0, 1, 2, 3].map(|side| area[side].as_u64().unwrap() as u32);
    desk.click(left + width / 2, top + height / 2);
    desk.write("ok");
    desk.key("Return");
    wait_until("the answer", || site.count("/given?ok") == 1);
}
