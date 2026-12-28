//! What the bars that Brume draws show of a tab: its card and its menu.

use serde_json::json;

use crate::{
    desk::Desk,
    harness::wait_until,
    native::{start, tabs},
    server::{Answer, Site},
};

fn has(desk: &Desk, id: &str) -> bool {
    let parts = desk.ask(json!({ "ask": "parts" }));
    let mut parts = parts.as_array().unwrap().iter();
    parts.any(|part| part["id"] == id)
}

/// The mouse is a real one: under Windows the tests only have messages, and the card leaves with the mouse.
#[test]
fn a_tab_shows_its_card_then_gives_its_address() {
    const FIRST: &str = "<style>html { background: #00aa00 }</style><title>First</title>";
    let second = Answer::Page("<title>Second</title>");
    let site = Site::start(&[("/", Answer::Page(FIRST)), ("/second", second)]);
    let desk = start(&site, &["--native", "--style", "simple"]);
    let first = format!("Tab({})", desk.state()["tabs"]["list"][0]["id"]);
    desk.key("ctrl+t");
    desk.write(&site.url("/second"));
    desk.key("Return");
    wait_until("the second page", || {
        desk.state()["page"]["title"] == "Second"
    });

    let (x, y) = desk.middle_of(&first);
    desk.point(x, y);
    wait_until("the card", || has(&desk, "TabLook"));
    wait_until("the picture of the page", || {
        desk.state()["tabs"]["list"][0]["picture"].is_u64()
    });
    desk.point(700, 600);
    wait_until("no card", || !has(&desk, "TabLook"));

    desk.click_on_the_right(x, y);
    wait_until("the menu", || has(&desk, "MenuLine(3)"));
    let parts = desk.ask(json!({ "ask": "parts" }));
    let mut parts = parts.as_array().unwrap().iter();
    let line = parts.find(|part| part["name"] == "Copy the address");
    desk.click_on_part(line.unwrap()["id"].as_str().unwrap());
    wait_until("no menu", || !has(&desk, "MenuFrame"));
    let before = site.count("/");
    desk.key("ctrl+t");
    wait_until("the new tab", || tabs(&desk) == 3);
    desk.key("ctrl+v");
    desk.key("Return");
    wait_until("the address of the first page", || site.count("/") > before);
}

/// The mouse goes from the tag to the list, which opens under it.
#[test]
fn a_folded_group_lists_its_tabs_under_the_mouse() {
    const FIRST: &str = "<style>html { background: #00aa00 }</style><title>First</title>";
    let second = Answer::Page("<title>Second</title>");
    let site = Site::start(&[("/", Answer::Page(FIRST)), ("/second", second)]);
    let desk = start(&site, &["--native", "--style", "simple"]);
    let first = desk.state()["tabs"]["list"][0]["id"].clone();
    let button = desk.middle_of("Collapse");
    // What helps under the mouse is a window too, and the places are those of the last one.
    let leave = || {
        desk.point(900, 700);
        wait_until("no help", || desk.middle_of("Collapse") == button);
    };
    // Its name is asked by a page.
    let (x, y) = desk.middle_of(&format!("Tab({first})"));
    desk.click_on_the_right(x, y);
    wait_until("the menu", || has(&desk, "MenuLine(1)"));
    desk.click_on_part("MenuLine(1)");
    wait_until("the groups", || has(&desk, "BranchLine(0)"));
    desk.click_on_part("BranchLine(0)");
    let is_there = || desk.state()["tabs"]["groups"][0]["id"].is_u64();
    wait_until("the group", || {
        desk.write("Reading");
        desk.key("Return");
        is_there()
    });
    desk.key("ctrl+t");
    desk.write(&site.url("/second"));
    desk.key("Return");
    wait_until("the second page", || {
        desk.state()["page"]["title"] == "Second"
    });
    let head = format!("Column(Group({}))", desk.state()["tabs"]["groups"][0]["id"]);
    desk.click_on_part(&head);
    wait_until("the group is folded", || {
        !has(&desk, &format!("Tab({first})"))
    });
    leave();
    let wide = desk.middle_of(&head).0;
    desk.click_on_part("Collapse");
    leave();
    wait_until("the narrow column", || desk.middle_of(&head).0 < wide - 50);
    let (x, y) = desk.middle_of(&head);
    desk.point(x, y);
    wait_until("the list", || has(&desk, "InList(Frame)"));
    let (x, y) = desk.middle_of(&format!("Tab({first})"));
    desk.point(x, y);
    desk.click(x, y);
    wait_until("the first page", || {
        desk.state()["page"]["title"] == "First"
    });
    desk.point(900, 700);
    wait_until("no list", || !has(&desk, "InList(Frame)"));
}
