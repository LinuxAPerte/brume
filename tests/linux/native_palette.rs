//! The command palette that Brume draws itself, with the option `--native`.

use serde_json::json;

use crate::{
    desk::Desk,
    harness::wait_until,
    native::{has_part, tabs, views},
    server::{Answer, Site},
};

/// Tells the site which keys it hears.
const PAGE: &str = "<style>html { background: #00aa00 }</style><title>First</title><body tabindex=0>
<script>onkeydown = event => event.ctrlKey || event.key === 'Control' || fetch('/heard?' + event.key)</script>";

/// What is typed, the mouse and the full screen. The page of the interface never comes for it.
#[test]
fn it_is_used_with_the_keyboard_and_the_mouse() {
    let text = Answer::Page("<style>html { background: #0000aa }</style><title>Typed</title>");
    let site = Site::start(&[
        ("/", Answer::Page(PAGE)),
        ("/typed", text),
        ("/full", text),
        ("/heard", text),
    ]);
    let arguments = ["--native", "--steered"];
    let desk = Desk::start_with(
        &arguments,
        &json!({ "language": "english" }),
        &site.url("/"),
    );
    let is_open = || has_part(&desk, "PaletteFrame");
    wait_until("the page", || desk.pixels([0, 0xaa, 0]).len() > 100_000);
    desk.click_on_page(1);

    desk.key("ctrl+k");
    wait_until("the palette", is_open);
    desk.key("Escape");
    wait_until("the end of the palette", || !is_open());
    // The page has the keyboard again, and heard nothing before.
    assert!(
        !site
            .requests()
            .iter()
            .any(|request| request.path.starts_with("/heard"))
    );
    desk.key("a");
    wait_until("the page hears", || site.count("/heard?a") == 1);

    // From the menu, then with the mouse.
    desk.click_on_part("Menu");
    wait_until("the menu", || has_part(&desk, "MenuLine(2)"));
    desk.click_on_part("MenuLine(2)");
    wait_until("the palette of the menu", is_open);
    desk.write("new tab");
    desk.click_on_part("Result(0)");
    wait_until("the new tab", || tabs(&desk) == 2);
    assert!(!is_open());

    // The first one is found by its name.
    desk.key("ctrl+k");
    desk.write("first");
    desk.key("Return");
    wait_until("the first tab", || desk.state()["page"]["title"] == "First");
    desk.key("ctrl+k");
    desk.write(&site.url("/typed"));
    desk.key("Return");
    wait_until("the address", || site.count("/typed") == 1);

    // Without its bars, Brume asks for an address there.
    desk.key("F11");
    wait_until("the full screen", || {
        desk.state()["window"]["fullscreen"] == true
    });
    desk.key("ctrl+l");
    wait_until("the palette of the full screen", is_open);
    desk.write(&site.url("/full"));
    desk.key("Return");
    wait_until("the address in the full screen", || {
        site.count("/full") == 1
    });
    assert_eq!(views(&desk), 1, "only the page");
    assert_eq!(site.count("/heard?a"), 1);
}
