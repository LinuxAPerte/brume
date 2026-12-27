//! The tabs at the top: the tags of their groups, and their height.

use std::{thread, time::Duration};

use serde_json::{Value, json};

use crate::{
    harness::{Browser, devtools, profile::Profile},
    motion::{IS_QUIET, site, three_tabs},
    settings_pages::in_each_style,
};

const NAMES: &str =
    "[...document.querySelectorAll('.tab-strip .tab-title, .tab-strip .group-label')]
    .map((one) => one.textContent).join()";

const SHOWN: &str = "[...document.querySelectorAll('.tab-strip [data-tab]')].map((one) => Number(one.dataset.tab)).join()";

fn start(settings: Value) -> Profile {
    let mut settings = settings;
    settings["tabLayout"] = json!("horizontal");
    Profile::new("", settings)
}

fn group(browser: &Browser, tabs: &[&Value]) {
    let new = json!({ "action": "new", "tab": tabs[0], "name": "Sea", "colour": 4 });
    browser.send("group", new);
    browser.until("S.tabs.groups.length === 1");
    let group = browser.get("S.tabs.groups[0].id");
    for tab in &tabs[1..] {
        browser.send(
            "group",
            json!({ "action": "move", "tab": tab, "group": group }),
        );
    }
}

#[test]
fn a_tag_folds_its_group_at_the_top() {
    let site = site();
    for settings in in_each_style(json!({})) {
        let profile = start(settings);
        let browser = profile.start_with(&["--web"]);
        let ids = three_tabs(&browser, &site);
        group(&browser, &[&ids[0], &ids[1]]);
        let interface = browser.interface();
        interface.until(&format!("{NAMES} === 'Sea,A,B,C'"));

        // C is in use: the group hides all of its own.
        interface.click(".group-head");
        interface.until(&format!("{NAMES} === 'Sea,C'"));
        assert_eq!(
            interface.eval("document.querySelector('.group-head').textContent"),
            "Sea2"
        );
        interface.click(".group-head");
        interface.until(&format!("{NAMES} === 'Sea,A,B,C'"));

        // The tab in use stays, or nothing would say where the user is.
        interface.until(IS_QUIET);
        interface.click(&format!("[data-tab=\"{}\"]", ids[1]));
        browser.until(&format!("S.tabs.active === {}", ids[1]));
        interface.click(".group-head");
        interface.until(&format!("{NAMES} === 'Sea,B,C'"));
        interface.until(IS_QUIET);
        interface.click(&format!("[data-tab=\"{}\"]", ids[2]));
        interface.until(&format!("{NAMES} === 'Sea,C'"));
        browser.close();
    }
}

#[test]
fn a_group_is_made_and_changed_with_the_mouse_at_the_top() {
    let site = site();
    for settings in in_each_style(json!({})) {
        let profile = start(settings);
        let browser = profile.start_with(&["--web"]);
        let ids = three_tabs(&browser, &site);
        let interface = browser.interface();
        interface.eval(&format!(
            "FILES['panels.js'].openPanel('group-edit', {{ tab: {}, x: 200, y: 60 }}); 0",
            ids[1]
        ));
        interface.until("document.activeElement.matches('.group-card input[type=text]')");
        interface.type_text("Sea");
        interface.click(".group-colours input:nth-child(6)");
        interface.click(".group-card [type=submit]");
        browser.until("S.tabs.groups[0]?.name === 'Sea' && S.tabs.groups[0].colour === 5");
        interface.until(&format!("{NAMES} === 'Sea,B,A,C'"));

        interface.right_click(".group-head");
        interface.until("document.querySelector('.group-colours input:nth-child(6)').checked");
        interface.click(".group-colours input:nth-child(8)");
        interface.click(".group-card [type=submit]");
        browser.until("S.tabs.groups[0].colour === 7");
        interface.until("!document.querySelector('.group-card')");
        interface.right_click(".group-head");
        interface.until("document.querySelector('.group-card')");
        interface.click(".group-card .button:not([type=submit])");
        browser.until("S.tabs.list.filter((tab) => tab.group !== null).length === 2");
        browser.close();
    }
}

#[test]
fn the_height_of_the_tabs_counts_wherever_they_are() {
    let site = site();
    let places = [
        ("vertical", false),
        ("vertical", true),
        ("horizontal", false),
    ];
    for settings in in_each_style(json!({ "tabHeight": 28 })) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        browser.open(&site.url("/a"));
        let interface = browser.interface();
        let page = browser.page(&site.url("/a"));
        for (layout, is_narrow) in places {
            println!("{layout}, narrow: {is_narrow}");
            browser.set("sidebarCollapsed", json!(is_narrow));
            browser.set("tabLayout", json!(layout));
            let measure = |height: u8| {
                browser.set("tabHeight", json!(height));
                interface.until(&format!(
                    "document.documentElement.style.getPropertyValue('--tab-height') === '{height}px'"
                ));
                let top =
                    "Math.round(document.querySelector('#content').getBoundingClientRect().height)";
                let room = interface.eval(top);
                // The page fills what the bars leave to it.
                page.until(&format!("Math.abs(innerHeight - {room}) <= 4"));
                let size = "document.querySelector('.frame > :not(.column) .tab').offsetHeight";
                (
                    interface.eval(size).as_i64().unwrap(),
                    room.as_i64().unwrap(),
                )
            };
            let (small, more_room) = measure(28);
            let (large, less_room) = measure(44);
            assert_eq!(large - small, 16);
            let bars = if layout == "horizontal" { 16 } else { 0 };
            assert_eq!(more_room - less_room, bars);
        }
        browser.close();
    }
}

fn point(interface: &devtools::Page, selector: &str) {
    let place = interface.eval(&format!(
        "(() => {{ const box = document.querySelector('{selector}').getBoundingClientRect(); return [box.x + box.width / 2, box.y + box.height / 2]; }})()"
    ));
    let moved = json!({ "type": "mouseMoved", "x": place[0], "y": place[1] });
    interface.call("Input.dispatchMouseEvent", moved);
}

#[test]
fn the_card_of_a_tag_goes_away_with_the_click_that_opens_the_group() {
    let site = site();
    for settings in in_each_style(json!({})) {
        let profile = start(settings);
        let browser = profile.start_with(&["--web"]);
        let ids = three_tabs(&browser, &site);
        group(&browser, &[&ids[0], &ids[1]]);
        let interface = browser.interface();
        for waits_for_the_card in [true, false] {
            browser.send(
                "group",
                json!({ "action": "fold", "id": browser.get("S.tabs.groups[0].id"), "folded": true }),
            );
            interface.until(&format!("{NAMES} === 'Sea,C'"));
            interface.until(IS_QUIET);
            point(&interface, ".new-tab");
            point(&interface, ".group-head");
            if waits_for_the_card {
                interface.until("document.querySelector('.group-card')");
            }
            interface.click(".group-head");
            interface.until(&format!("{NAMES} === 'Sea,A,B,C'"));
            point(&interface, ".new-tab");
            // Longer than what the card waits for before it opens or closes.
            thread::sleep(Duration::from_millis(600));
            assert_eq!(
                interface.eval("document.querySelectorAll('.group-card').length"),
                0
            );
        }
        browser.close();
    }
}

/// What is dragged, and what the keyboard chooses, follow the order of the list.
#[test]
fn a_tab_opened_from_a_group_has_the_place_where_it_is_shown() {
    let site = site();
    for settings in in_each_style(json!({})) {
        let profile = start(settings);
        let browser = profile.start_with(&["--web"]);
        let ids = three_tabs(&browser, &site);
        group(&browser, &[&ids[0], &ids[1]]);
        for (action, count) in [("new-tab", 4), ("settings", 5)] {
            browser.send("select-tab", json!({ "id": ids[0] }));
            browser.until(&format!("S.tabs.active === {}", ids[0]));
            browser.run(action);
            browser.until(&format!(
                "S.tabs.list.length === {count} && S.tabs.active !== {}",
                ids[0]
            ));
            let list = browser.get("S.tabs.list.map((tab) => tab.id).join()");
            browser.interface().until(&format!("{SHOWN} === {list}"));
            assert_eq!(browser.get("S.tabs.list.at(-1).id"), ids[2]);
        }
        browser.close();
    }
}

#[test]
fn the_links_of_a_pinned_tab_open_in_order_after_the_groups() {
    let site = site();
    for settings in in_each_style(json!({})) {
        let profile = start(settings);
        let browser = profile.start_with(&["--web"]);
        let ids = three_tabs(&browser, &site);
        browser.send("group", json!({ "action": "pin", "tab": ids[0] }));
        browser.until("S.tabs.list[0].pin !== null");
        group(&browser, &[&ids[1]]);
        browser.send("select-tab", json!({ "id": ids[0] }));
        browser.until(&format!("S.tabs.active === {}", ids[0]));
        for count in [4, 5] {
            let link = json!({ "input": site.url("/b"), "newTab": true, "background": true });
            browser.send("navigate", link);
            browser.until(&format!("S.tabs.list.length === {count}"));
        }
        browser.send("duplicate-tab", json!({ "id": ids[0] }));
        browser.until("S.tabs.list.length === 6");
        let list = browser.get("S.tabs.list.map((tab) => tab.id)");
        browser
            .interface()
            .until(&format!("{SHOWN} === '{list}'.slice(1, -1)"));
        let place = |id: &Value| list.as_array().unwrap().iter().position(|one| one == id);
        assert_eq!(
            (place(&ids[0]), place(&ids[1]), place(&ids[2])),
            (Some(0), Some(1), Some(5))
        );
        // The copy is next to its tab, then the links from the first one.
        let (first, second) = (list[3].as_u64(), list[4].as_u64());
        assert!(first < second, "{list}");
        browser.close();
    }
}
