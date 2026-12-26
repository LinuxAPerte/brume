//! The bars that Brume draws itself, with the option `--native`.

use std::{
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{
    PAPER,
    desk::Desk,
    harness::wait_until,
    server::{Answer, Site},
};

/// Colors of the pages: see `is_seen`.
const GREEN: [u8; 3] = [0, 0xaa, 0];
const BLUE: [u8; 3] = [0, 0, 0xaa];

macro_rules! green {
    ($text:literal) => {
        Answer::Page(concat!(
            "<style>html { background: #00aa00 }</style>",
            $text
        ))
    };
}

macro_rules! blue {
    ($text:literal) => {
        Answer::Page(concat!(
            "<style>html { background: #0000aa }</style>",
            $text
        ))
    };
}

fn site() -> Site {
    Site::start(&[
        ("/", green!("<title>First</title>")),
        ("/second", Answer::Page("<title>Second</title>")),
    ])
}

/// The first page of the site is green.
pub fn start(site: &Site, options: &[&str]) -> Desk {
    let address = site.url("/");
    let options = [options, &["--steered"]].concat();
    let desk = Desk::start_with(&options, &json!({}), &address);
    wait_until("the page", || is_seen(&desk, &address, GREEN));
    desk
}

/// Whether the page can be clicked. Brume knows a page before the engine has drawn it: until then nobody sees it, and
/// a click is lost, whatever the interface is.
fn is_seen(desk: &Desk, address: &str, color: [u8; 3]) -> bool {
    is_drawn(desk, address) && desk.pixels(color).len() > 100_000
}

fn is_drawn(desk: &Desk, address: &str) -> bool {
    let page = &desk.state()["page"];
    page["url"] == address && page["painted"] == true
}

pub fn tabs(desk: &Desk) -> usize {
    let state = desk.state();
    state["tabs"]["list"].as_array().map_or(0, Vec::len)
}

pub fn has_part(desk: &Desk, name: &str) -> bool {
    let parts = desk.ask(json!({ "ask": "parts" }));
    let mut parts = parts.as_array().into_iter().flatten();
    parts.any(|part| part["id"] == name)
}

#[test]
fn an_address_is_typed_and_tabs_are_opened_and_closed() {
    let site = site();
    let desk = start(&site, &["--native"]);
    let second = site.url("/second");
    desk.click_on_part("Address");
    desk.write(&second);
    wait_until("the list", || has_part(&desk, "Result(0)"));
    desk.key("Return");
    wait_until("the typed address", || is_drawn(&desk, &second));
    assert!(!has_part(&desk, "Result(0)"), "the list is closed");

    desk.key("ctrl+t");
    wait_until("the new tab", || tabs(&desk) == 2);
    let active = desk.state()["tabs"]["active"].clone();
    desk.click_on_part(&format!("CloseTab({active})"));
    wait_until("one tab again", || tabs(&desk) == 1);
    assert!(is_drawn(&desk, &second));
}

/// A mail cuts a long address in two lines: the page that opens must not be the one of the first line.
#[test]
fn a_pasted_address_in_two_lines_is_whole_again() {
    let page = green!(
        "<title>Mail</title><textarea style='position:fixed;inset:0;background:#00aa00'></textarea>\
        <script>document.querySelector('textarea').value = location.href + 'sec\\nond'</script>"
    );
    let site = Site::start(&[
        ("/", page),
        ("/second", Answer::Page("<title>Second</title>")),
    ]);
    let desk = start(&site, &["--native"]);
    desk.click_on_page(1);
    desk.key("ctrl+a");
    desk.key("ctrl+c");
    desk.click_on_part("Address");
    desk.key("ctrl+v");
    desk.key("Return");
    let second = site.url("/second");
    wait_until("the whole address", || is_drawn(&desk, &second));
}

/// Programs that show a page or the interface.
pub fn views(desk: &Desk) -> usize {
    let names = desk.processes().into_iter();
    names.filter(|name| name.starts_with("WebKitWeb")).count()
}

/// The main menu is drawn by Brume. The settings are still a page, which must only take its memory while it is used.
#[test]
fn the_menu_is_drawn_and_the_page_of_the_settings_comes_and_goes() {
    let desk = start(&site(), &["--native"]);
    assert_eq!(views(&desk), 1, "only the page");
    let is_open = || has_part(&desk, "MenuLine(0)");
    desk.click_on_part("Menu");
    wait_until("the menu", is_open);
    desk.key("Escape");
    wait_until("the end of the menu", || !is_open());

    // With the keyboard, the first line is a new tab.
    desk.click_on_part("Menu");
    wait_until("the menu again", is_open);
    desk.key("Down");
    desk.key("Return");
    wait_until("the new tab", || tabs(&desk) == 2);
    assert!(!is_open());
    assert_eq!(views(&desk), 1, "no page for the menu");

    desk.click_on_part("Menu");
    wait_until("the menu for the settings", is_open);
    // The last line, with the keyboard.
    desk.key("Up");
    desk.key("Return");
    wait_until("the page of the settings", || views(&desk) == 2);
    assert_eq!(desk.state()["page"]["kind"], "settings");
    desk.key("ctrl+w");
    wait_until("the end of the page of the settings", || views(&desk) == 1);
}

/// The menu of a right click in a page, and what it copies.
#[test]
fn a_page_has_a_menu_without_the_page_of_the_interface() {
    let link = green!(
        "<title>Link</title><a href='/second?utm_source=x' style='position:fixed;inset:0'>Link</a>"
    );
    let site = Site::start(&[
        ("/", link),
        ("/second", Answer::Page("<title>Second</title>")),
    ]);
    let desk = start(&site, &["--native"]);
    let is_open = || has_part(&desk, "MenuLine(0)");
    let right_click = || {
        desk.click_on_page(3);
        wait_until("the menu", is_open);
    };
    right_click();
    assert_eq!(views(&desk), 1, "no page for the menu");
    desk.key("Escape");
    wait_until("the end of the menu", || !is_open());

    right_click();
    desk.click_on_part("MenuLine(3)");
    wait_until("the menu is closed", || !is_open());
    desk.click_on_part("Address");
    desk.key("ctrl+a");
    desk.key("ctrl+v");
    desk.key("Return");
    let second = site.url("/second");
    wait_until("the copied address, without what follows the user", || {
        is_drawn(&desk, &second)
    });

    desk.key("alt+Left");
    wait_until("the first page", || is_seen(&desk, &site.url("/"), GREEN));
    right_click();
    desk.click_on_part("MenuLine(0)");
    wait_until("the link in a new tab", || tabs(&desk) == 2);
}

/// A question of a page is drawn by Brume, and its answer reaches the page.
#[test]
fn a_page_asks_without_the_page_of_the_interface() {
    let ask = green!(
        "<title>Ask</title><body style='position:fixed;inset:0' onclick=\"fetch('/' + confirm('Yes?'))\">"
    );
    let site = Site::start(&[
        ("/", ask),
        ("/true", Answer::Page("")),
        ("/false", Answer::Page("")),
    ]);
    let desk = start(&site, &["--native"]);
    let is_asked = || has_part(&desk, "Question");
    let ask = |count| {
        desk.click_on_page(1);
        wait_until(&format!("question {count}"), is_asked);
        assert_eq!(views(&desk), 1, "no page for the question");
    };
    ask(1);
    desk.key("Escape");
    wait_until("no", || site.count("/false") == 1);
    wait_until("the end of the question", || !is_asked());
    ask(2);
    desk.key("Return");
    wait_until("yes with the keyboard", || site.count("/true") == 1);
    ask(3);
    desk.click_on_part("Agree");
    wait_until("yes with the button", || site.count("/true") == 2);
    wait_until("the end of the last question", || !is_asked());
    assert_eq!(views(&desk), 1);
}

/// The field of the system is with the question, and has the keyboard at once.
#[test]
fn a_page_receives_what_is_written_in_its_question() {
    let ask = green!(
        "<title>Ask</title><body style='position:fixed;inset:0' \
        onclick=\"fetch('/' + prompt('Your name?', 'Ada'))\">"
    );
    let site = Site::start(&[
        ("/", ask),
        ("/Grace", Answer::Page("")),
        ("/null", Answer::Page("")),
    ]);
    let desk = start(&site, &["--native"]);
    let is_asked = || has_part(&desk, "Written");
    desk.click_on_page(1);
    wait_until("the question", is_asked);
    assert_eq!(views(&desk), 1, "no page for the question");
    desk.write("Grac");
    // To the buttons and back.
    desk.key("Tab");
    desk.key("shift+Tab");
    desk.key("End");
    desk.write("e");
    desk.key("Return");
    wait_until("the text", || site.count("/Grace") == 1);
    wait_until("the end of the question", || !is_asked());
    desk.click_on_page(1);
    wait_until("the question again", is_asked);
    desk.click_on_page(1);
    desk.key("Escape");
    wait_until("no text", || site.count("/null") == 1);
}

/// The name and the password go to the site, without the page of the interface.
#[test]
fn a_site_receives_its_password_from_the_bars() {
    let site = Site::start(&[
        ("/", green!("<title>First</title>")),
        (
            "/locked",
            Answer::Locked("<title>Inside</title>", "<title>Refused</title>"),
        ),
    ]);
    let desk = start(&site, &["--native"]);
    desk.click_on_part("Address");
    desk.write(&site.url("/locked"));
    desk.key("Return");
    let is_asked = || has_part(&desk, "Password");
    wait_until("the question", is_asked);
    assert_eq!(views(&desk), 1, "no page for the question");
    desk.write("ada");
    desk.key("Tab");
    desk.write("lamp-4821-post");
    let parts = desk.ask(json!({ "ask": "parts" })).to_string();
    assert!(!parts.contains("lamp-4821"), "{parts}");
    desk.key("Return");
    wait_until("the page behind the password", || {
        desk.state()["page"]["title"] == "Inside"
    });
}

/// A page that makes its user click quickly gets nothing from a question that appears under the mouse.
#[test]
fn a_page_cannot_put_a_permission_under_a_click() {
    macro_rules! ask {
        ($color:ident) => {
            $color!(
                "<title>Place</title><body style='position:fixed;inset:0' onclick=\"\
                navigator.geolocation.getCurrentPosition(() => 0, error => fetch('/error' + error.code))\">"
            )
        };
    }
    let start_site = |page| Site::start(&[("/", page), ("/error1", Answer::Page(""))]);
    let (site, other) = (start_site(ask!(green)), start_site(ask!(blue)));
    let desk = start(&site, &["--native"]);
    let is_asked = || has_part(&desk, "Question");
    desk.click_on_page(1);
    wait_until("the question", is_asked);
    assert_eq!(views(&desk), 1, "no page for the question");
    desk.click_on_part("Refuse");
    wait_until("no, at once", || site.count("/error1") == 1);
    wait_until("the end of the question", || !is_asked());

    // An answer stays for its site.
    desk.click_on_part("Address");
    desk.key("ctrl+a");
    desk.write(&other.url("/"));
    desk.key("Return");
    wait_until("the other site", || is_seen(&desk, &other.url("/"), BLUE));
    desk.click_on_page(1);
    wait_until("the question of the other site", is_asked);
    let (x, y) = desk.middle_of("Accept");
    for _ in 0..3 {
        desk.click(x, y);
        thread::sleep(Duration::from_secs(2));
        assert!(is_asked(), "the mouse did not move over the button");
    }
    desk.point(x - 12, y);
    desk.point(x, y);
    desk.click(x, y);
    wait_until("yes, on purpose", || !is_asked());
    assert_eq!(other.count("/error1"), 0, "it was not a refusal");
}

/// The page takes the keyboard each time it is clicked, also while its question is there.
#[test]
fn a_question_is_answered_without_the_mouse() {
    // The question comes only once.
    macro_rules! ask {
        ($color:ident) => {
            $color!(
                "<title>Place</title><body style='position:fixed;inset:0' onclick=\"\
                onclick = null; navigator.geolocation.getCurrentPosition(\
                () => 0, error => fetch('/error' + error.code))\">"
            )
        };
    }
    let start_site = |(page, color)| {
        let site = Site::start(&[("/", page), ("/error1", Answer::Page(""))]);
        (site, color)
    };
    // An answer stays for its site. More than one is only for a computer that is too slow to be quick.
    let sites = [
        (ask!(green), GREEN),
        (ask!(blue), BLUE),
        (ask!(green), GREEN),
        (ask!(blue), BLUE),
    ]
    .map(start_site);
    let desk = start(&sites[0].0, &["--native"]);
    let is_asked = || has_part(&desk, "Question");
    let asking = sites.iter().find(|(site, color)| {
        if !is_drawn(&desk, &site.url("/")) {
            desk.click_on_part("Address");
            desk.write(&site.url("/"));
            desk.key("Return");
            wait_until("the next site", || is_seen(&desk, &site.url("/"), *color));
        }
        desk.quickly_click_on_page_and_press(&[]);
        wait_until("the question", is_asked);
        let seen = Instant::now();
        desk.quickly_click_on_page_and_press(&["Tab", "Tab", "Tab", "Return", "Return", "Return"]);
        let late = seen.elapsed();
        let is_there = is_asked();
        assert!(
            is_there || late > Duration::from_secs(1),
            "an answer after {late:?}"
        );
        is_there
    });
    let (site, _) = asking.expect("keys that are quick enough");
    thread::sleep(Duration::from_secs(2));
    desk.key("Return");
    wait_until("yes, with the keyboard only", || !is_asked());
    assert_eq!(site.count("/error1"), 0, "it was not a refusal");
}

/// The bar of a bubble, and the notice that tells how to leave the full screen.
#[test]
fn a_bubble_and_the_full_screen_need_no_page_of_the_interface() {
    let site = site();
    let desk = start(&site, &["--native"]);
    desk.key("ctrl+shift+b");
    wait_until("the bar of the bubble", || has_part(&desk, "CutWire"));
    wait_until("the page in the bubble", || is_drawn(&desk, &site.url("/")));
    let count = views(&desk);
    desk.click_on_part("CutWire");
    wait_until("the wire is cut", || !has_part(&desk, "CutWire"));
    assert_eq!(desk.state()["page"]["bubble"]["cut"], true);

    desk.quickly_press(&["F11"]);
    wait_until("the notice", || has_part(&desk, "Fullscreen"));
    assert!(!has_part(&desk, "Menu"), "the bars are hidden");
    wait_until("the end of the notice", || !has_part(&desk, "Fullscreen"));
    assert_eq!(desk.state()["window"]["fullscreen"], true);
    desk.key("F11");
    wait_until("the bars", || has_part(&desk, "Menu"));
    assert_eq!(views(&desk), count, "no page for all this");
}

/// Without the notice, a page that fills the screen could draw a false address bar. What the program says of its notice
/// is not enough here: it has to be on the screen, above the page.
#[test]
fn the_whole_screen_comes_with_a_notice_above_the_page() {
    let page = green!(
        "<title>Whole</title><body style='position:fixed;inset:0' \
        onclick='document.documentElement.requestFullscreen()'>"
    );
    let site = Site::start(&[("/", page)]);
    let desk = start(&site, &["--native"]);
    let top = || desk.pixels(GREEN).first().map(|(_, y)| *y);
    // A thin border of the window stays around the page.
    let is_whole = || top().is_some_and(|y| y < 10);
    // The bars have this color too, but they are not there any more.
    let is_told = || is_whole() && desk.pixels(PAPER).len() > 5_000;
    let label = || {
        let parts = desk.ask(json!({ "ask": "parts" }));
        let mut parts = parts.as_array().into_iter().flatten();
        let notice = parts.find(|part| part["id"] == "Fullscreen");
        notice.map_or(Value::Null, |part| part["name"].clone())
    };
    for by_page in [true, false] {
        assert!(!is_whole(), "the bars are there");
        if by_page {
            desk.quickly_click_on_page_and_press(&[]);
        } else {
            desk.quickly_press(&["F11"]);
        }
        wait_until("the whole screen", is_whole);
        wait_until("the notice on the screen", is_told);
        let seen = Instant::now();
        let names_the_site = label().as_str().map(|label| label.contains("127.0.0.1"));
        assert_eq!(names_the_site, Some(by_page), "{}", label());
        wait_until("the end of the notice", || !is_told());
        assert!(is_whole(), "only the notice went away");
        let time = seen.elapsed();
        assert!(time > Duration::from_secs(1), "read in {time:?}");
        desk.key(if by_page { "Escape" } else { "F11" });
        wait_until("the bars", || top().is_some_and(|y| y > 40));
    }
    assert_eq!(views(&desk), 1, "no page for all this");
}

/// The search in the page, from the first letter to the page that has the keyboard again.
#[test]
fn a_page_is_searched_without_the_page_of_the_interface() {
    let site = Site::start(&[("/", green!("<title>Text</title><p>one two one</p>"))]);
    let desk = start(&site, &["--native"]);
    let found = || desk.state()["page"]["found"].clone();
    desk.key("ctrl+f");
    wait_until("the bar", || has_part(&desk, "Find"));
    desk.write("one");
    wait_until("the first result", || found() == json!([1, 2]));
    desk.key("Return");
    wait_until("the second result", || found() == json!([2, 2]));
    desk.click_on_part("FindPrevious");
    wait_until("the first result again", || found() == json!([1, 2]));
    assert_eq!(views(&desk), 1, "no page for the search");
    desk.key("Escape");
    wait_until("the end of the search", || !has_part(&desk, "Find"));
    assert_eq!(found(), Value::Null);
}

/// The option is not there by default: the interface is then the same page as before, and the sites see no
/// difference.
#[test]
fn the_option_changes_nothing_when_it_is_off_and_nothing_for_the_sites() {
    let seen = |options: &[&str]| {
        let site = site();
        let desk = start(&site, options);
        let has_parts = desk.ask(json!({ "ask": "parts" })) != Value::Null;
        let requests = site.requests().into_iter();
        let paths: Vec<String> = requests.map(|request| request.path).collect();
        (has_parts, paths, views(&desk))
    };
    let (web, native) = (seen(&["--web"]), seen(&["--native"]));
    assert_eq!((web.0, web.2), (false, 2), "the page and the interface");
    assert_eq!((native.0, native.2), (true, 1), "only the page");
    assert!(!web.1.is_empty());
    assert_eq!(web.1, native.1, "requests");
}
