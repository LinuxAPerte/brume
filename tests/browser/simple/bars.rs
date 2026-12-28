//! The bars that Brume draws itself, in the simple style.

use serde_json::{Value, json};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_ESCAPE, VK_K};

use super::{fill, fold, with_scene};
use crate::{
    harness::{profile::Profile, wait_until},
    server::{Answer::*, Site},
};

const OPTIONS: [&str; 3] = ["--native", "--style", "simple"];

#[test]
fn the_drawn_column_does_what_the_one_of_the_page_does() {
    let site = Site::start(&[
        ("/a", Page("<title>A</title>")),
        ("/b", Page("<title>B</title>")),
        ("/c", Page("<title>C</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&OPTIONS);
    browser.open(&site.url("/a"));
    browser.open_tab(&site.url("/b"));
    browser.open_tab(&site.url("/c"));
    let tabs = browser.get("S.tabs.list.map((tab) => tab.id)");
    let tab = |index: usize| format!("Tab({})", tabs[index]);

    browser.click_on_part(&tab(1));
    browser.until("S.page.title === 'B'");

    browser.send(
        "group",
        json!({ "action": "new", "tab": tabs[1], "name": "Reading" }),
    );
    let group = browser.get("S.tabs.groups[0].id");
    let head = format!("Column(Group({group}))");
    assert_eq!(browser.names_of("Column(Group("), ["Reading, 1\u{a0}tab"]);
    browser.click_on_part(&head);
    browser.until("S.tabs.groups[0].isFolded");
    wait_until("the group is folded", || !browser.has_part(&tab(1)));
    browser.click_on_part(&head);
    wait_until("the group is open again", || browser.has_part(&tab(1)));

    browser.send("group", json!({ "action": "pin", "tab": tabs[0] }));
    let pin = browser.get("S.tabs.pins[0].id");
    wait_until("the site has its own place", || !browser.has_part(&tab(0)));
    browser.click_on_part(&format!("Column(Pin({pin}))"));
    browser.until("S.page.title === 'A'");

    assert!(!browser.has_page_of_the_interface());
    browser.click_on_part("Column(Overview)");
    wait_until("the page that shows every tab", || {
        browser.has_page_of_the_interface()
    });
}

/// The groups that its menu opens, and the way back once it is closed. Its card needs a mouse that stays: see
/// `tests/linux/native_menu.rs`.
#[test]
fn a_tab_has_its_menu_in_the_drawn_bars() {
    let site = Site::start(&[
        ("/a", Page("<title>A</title>")),
        ("/b", Page("<title>B</title>")),
    ]);
    let profile = Profile::new("", json!({ "language": "english" }));
    let browser = profile.start_with(&OPTIONS);
    browser.open(&site.url("/a"));
    browser.open_tab(&site.url("/b"));
    let tabs = browser.get("S.tabs.list.map((tab) => tab.id)");
    let tab = |index: usize| format!("Tab({})", tabs[index]);

    let new = json!({ "action": "new", "tab": tabs[1], "name": "Reading" });
    browser.send("group", new);
    browser.until("S.tabs.groups.length === 1");
    let line = |name: &str| {
        let names = browser.names_of("MenuLine(");
        assert_eq!(names[1..3], ["Move to", "Duplicate"], "{names:?}");
        let parts = browser.parts();
        let mut parts = parts.as_array().unwrap().iter();
        let is_line = |id: &Value| id.as_str().is_some_and(|id| id.starts_with("MenuLine("));
        let line = parts.find(|part| part["name"] == name && is_line(&part["id"]));
        line.unwrap()["id"].as_str().unwrap().to_owned()
    };
    browser.right_click_on_part(&tab(0));
    wait_until("the menu of the tab", || browser.has_part("MenuFrame"));
    browser.click_on_part(&line("Move to"));
    wait_until("the groups", || browser.has_part("BranchFrame"));
    assert_eq!(browser.names_of("BranchLine("), ["Reading", "New group"]);
    browser.click_on_part("BranchLine(0)");
    browser.until("S.tabs.list.every((tab) => tab.group === S.tabs.groups[0].id)");

    browser.right_click_on_part(&tab(0));
    wait_until("the menu of the tab", || browser.has_part("MenuFrame"));
    browser.click_on_part(&line("Close"));
    browser.until("S.tabs.list.length === 1 && S.tabs.closedToday.length === 1");
    let is_open = || browser.has_part("PaletteFrame");
    browser.hold(&[VK_CONTROL], VK_K, || wait_until("the search", is_open));
    let results = browser.names_of("Result(");
    let is_closed = |name: &String| name.starts_with("A, Closed at ");
    let closed = results.iter().position(is_closed);
    let closed = closed.unwrap_or_else(|| panic!("{results:?}"));
    assert!(results.iter().any(|name| name == "Reading, 1\u{a0}tab"));
    browser.click_on_part(&format!("Result({closed})"));
    browser.until("S.page.title === 'A' && S.tabs.closedToday.length === 0");
    assert!(!browser.has_page_of_the_interface());
}

/// The words of its lines are not those of the Pixel style, which `keyboard.rs` reads.
#[test]
fn the_drawn_search_takes_the_keys_that_the_page_had() {
    const LISTENING: &str =
        "<title>A</title><input autofocus oninput=\"document.title = 'the page got ' + value\">";
    let site = Site::start(&[("/a", Page(LISTENING))]);
    let profile = Profile::new("", json!({ "language": "english" }));
    let browser = profile.start_with(&OPTIONS);
    let page = browser.open(&site.url("/a"));
    page.until("document.hasFocus()");
    let is_open = || browser.has_part("PaletteFrame");
    browser.hold(&[VK_CONTROL], VK_K, || wait_until("the search", is_open));
    browser.type_keys("set");
    wait_until("what is typed", || {
        let lines = browser.names_of("Result");
        lines.last().is_some_and(|line| line == "Search “set”")
    });
    browser.hold(&[], VK_ESCAPE, || {
        wait_until("the end of the search", || !is_open());
    });
    page.until("document.hasFocus()");
    assert_eq!(page.eval("document.querySelector('input').value"), "");
    assert!(!browser.has_page_of_the_interface());
}

#[test]
fn the_choice_of_the_fast_bars_counts_from_the_next_start() {
    let profile = Profile::new("", json!({ "style": "simple" }));
    let browser = profile.start_with(&["--web"]);
    browser.set("fastBars", json!(true));
    browser.close();
    let browser = profile.start();
    assert!(browser.has_part("Menu"));
    assert!(!browser.has_page_of_the_interface());
    browser.close();
    // The other style has its own bars, at once and at the next start.
    let browser = profile.start();
    // The page that has the choice may still be on its way.
    browser.run("settings");
    browser.set("style", json!("cells"));
    crate::harness::wait_until("the drawn bars are gone", || !browser.has_part("Menu"));
    browser.interface().until(
        "document.documentElement.dataset.style === 'cells' && document.querySelector('.finder')",
    );
    browser.run("new-tab");
    browser.until("S.tabs.list.length === 3");
    browser.close();
    let browser = profile.start_with(&["--style", "pixel"]);
    assert!(browser.has_page_of_the_interface());
    browser.set("style", json!("simple"));
    browser.close();
    // The command line wins over the settings.
    let browser = profile.start_with(&["--web"]);
    assert!(browser.has_page_of_the_interface());
}

#[test]
fn the_page_has_its_place_under_the_drawn_bars_at_the_top() {
    let site = Site::start(&[("/a", Page("<title>A</title>"))]);
    let profile = Profile::new("", json!({ "tabLayout": "horizontal" }));
    let browser = profile.start_with(&OPTIONS);
    let page = browser.open(&site.url("/a"));
    page.until("document.visibilityState === 'visible' && innerHeight > 300");
    let small = page.eval("innerHeight").as_f64().unwrap();
    // Fourteen more pixels for the tabs, and as many less for the page.
    browser.set("tabHeight", json!(28));
    page.until(&format!("innerHeight > {small}"));
    browser.close();
}

/// Next to those of the page of the interface: `BRUME_OPTIONS` chooses which ones are made.
#[test]
#[ignore = "only makes pictures"]
fn the_bars_as_they_are() {
    for theme in ["light", "dark"] {
        with_scene(json!({ "theme": theme }), |scene| {
            fill(scene);
            fold(scene, &["À lire", "Maison"]);
            scene.show("cotesauvage");
            scene.save(&format!("bars-{theme}"));
            scene.browser.set("sidebarCollapsed", json!(true));
            scene.save(&format!("bars-{theme}-narrow"));
            scene.browser.set("tabLayout", json!("horizontal"));
            scene.save(&format!("bars-{theme}-top"));
            scene.browser.set("tabLayout", json!("vertical"));
            scene.browser.set("sidebarCollapsed", json!(false));
            scene.browser.run("new-tab");
            scene.save(&format!("bars-{theme}-new-tab"));
            scene.browser.run("palette");
            scene.save(&format!("bars-{theme}-palette"));
        });
    }
}
