//! The menus of the tabs and of their groups: everything holds in them, and the mouse can reach it.

use std::{thread, time::Duration};

use serde_json::{Value, json};

use crate::{
    harness::{Browser, devtools, profile::Profile},
    motion::{IS_QUIET, site, three_tabs},
    settings_pages::in_each_style,
};

/// What goes out of its card, or out of the window.
const OUTSIDE: &str = "[...document.querySelectorAll('.group-card, .menu, .popover')].flatMap((card) => {
        const box = card.getBoundingClientRect();
        const holds = (outer, one) => one.left >= outer.left - 1 && one.right <= outer.right + 1;
        const page = { left: 0, right: innerWidth };
        const inside = [...card.querySelectorAll('*')].filter((one) => one.closest('.group-card, .menu, .popover') === card);
        const out = inside.filter((one) => one.getClientRects().length && !holds(box, one.getBoundingClientRect()));
        const isOut = !holds(page, box) || box.top < 0 || box.bottom > innerHeight;
        return [...(isOut ? [card] : []), ...out].map((one) => `${one.tagName}.${one.className}`);
    })";

fn move_to(interface: &devtools::Page, [x, y]: [f64; 2]) {
    let moved = json!({ "type": "mouseMoved", "x": x, "y": y });
    interface.call("Input.dispatchMouseEvent", moved);
}

fn middle(interface: &devtools::Page, selector: &str) -> [f64; 2] {
    let place = interface.eval(&format!(
        "(() => {{ const box = document.querySelector(`{selector}`).getBoundingClientRect(); return [box.x + box.width / 2, box.y + box.height / 2]; }})()"
    ));
    [0, 1].map(|index| place[index].as_f64().unwrap())
}

/// Like a hand: straight to the place, through everything that is between.
fn glide(interface: &devtools::Page, from: [f64; 2], to: [f64; 2]) {
    let length = (to[0] - from[0]).hypot(to[1] - from[1]);
    let steps = (length / 5.0).ceil();
    for step in 1..=steps as usize {
        let part = step as f64 / steps;
        move_to(
            interface,
            [0, 1].map(|index| from[index] + (to[index] - from[index]) * part),
        );
        thread::sleep(Duration::from_millis(8));
    }
}

fn new_group(browser: &Browser, tab: &Value, name: &str) {
    let count = browser.get("S.tabs.groups.length").as_u64().unwrap();
    browser.send(
        "group",
        json!({ "action": "new", "tab": tab, "name": name }),
    );
    browser.until(&format!("S.tabs.groups.length === {}", count + 1));
}

fn layouts() -> impl Iterator<Item = Value> {
    in_each_style(json!({})).into_iter().flat_map(|settings| {
        ["horizontal", "vertical"].map(|layout| {
            let mut settings = settings.clone();
            settings["tabLayout"] = json!(layout);
            settings
        })
    })
}

/// With the smallest window too.
fn sizes() -> impl Iterator<Item = Value> {
    layouts().flat_map(|settings| {
        let mut small = settings.clone();
        small["window"] =
            json!({ "x": 0, "y": 0, "width": 520, "height": 480, "maximized": false });
        [settings, small]
    })
}

#[test]
fn the_mouse_reaches_every_group_of_the_menu_of_a_tab() {
    let site = site();
    for settings in sizes() {
        // The tab can be out of sight there.
        let first = settings.get("window").map(|_| 60.0);
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let ids = three_tabs(&browser, &site);
        new_group(&browser, &ids[0], "Sea");
        new_group(&browser, &ids[1], "Forest");
        let interface = browser.interface();
        interface.until(IS_QUIET);
        let right = interface.eval("innerWidth - 40").as_f64().unwrap();
        // The second time, the menu is at the right of the window.
        for (x, group) in [(first, "Forest"), (Some(right), "Sea")] {
            let tab = format!(".frame [data-tab=\"{}\"]", ids[2]);
            match x {
                None => interface.right_click(&tab),
                Some(x) => drop(interface.eval(&format!(
                    "FILES['panels.js'].openPanel('tab-menu', {{ tab: {}, x: {x}, y: 60 }}); 0",
                    ids[2]
                ))),
            }
            interface.until("document.querySelector('.menu-branch')");
            move_to(&interface, [5.0, 5.0]);
            interface.until("!document.querySelector('.menu.is-branch')");
            interface.until(IS_QUIET);
            assert_eq!(
                interface.eval("document.querySelectorAll('.menu.is-branch').length"),
                0
            );
            let line = middle(&interface, ".menu-branch > button");
            move_to(&interface, line);
            interface.until("document.querySelector('.menu.is-branch')");
            interface.until(IS_QUIET);
            assert_eq!(interface.eval(OUTSIDE), json!([]));
            let rank = if group == "Sea" { 1 } else { 2 };
            let wanted = format!(".menu.is-branch .menu-item:nth-child({rank})");
            glide(&interface, line, middle(&interface, &wanted));
            // Longer than the time to cut the corner.
            thread::sleep(Duration::from_millis(400));
            assert_eq!(
                interface.eval("document.querySelectorAll('.menu.is-branch').length"),
                1
            );
            interface.click(&wanted);
            browser.until(&format!(
                "S.tabs.groups.find((one) => one.id === S.tabs.list.find((tab) => tab.id === {}).group)?.name === '{group}'",
                ids[2]
            ));
            interface.until("!document.querySelector('.menu')");
        }
        browser.close();
    }
}

#[test]
fn everything_holds_in_the_cards_of_a_group() {
    let site = site();
    for settings in sizes() {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let ids = three_tabs(&browser, &site);
        new_group(&browser, &ids[0], &"A long name ".repeat(3));
        let interface = browser.interface();
        interface.until(IS_QUIET);
        interface.right_click(".frame .group-head");
        interface.until("document.querySelector('.group-card.is-edit')");
        interface.until(IS_QUIET);
        assert_eq!(interface.eval(OUTSIDE), json!([]));

        // What the user chooses shows at once.
        interface.type_text("Sea");
        interface.click(".group-colours input:nth-child(8)");
        browser.until("S.tabs.groups[0].name === 'Sea' && S.tabs.groups[0].colour === 7");
        interface.click(".group-card [type=submit]");
        interface.until("!document.querySelector('.group-card')");
        assert_eq!(browser.get("S.tabs.groups[0].name"), json!("Sea"));

        // The strip has scrolled: a part of the tag is out of the window.
        for panel in ["group-edit", "group-list"] {
            interface.eval(&format!(
                "FILES['panels.js'].openPanel('{panel}', {{ group: {}, x: -120, y: innerHeight - 30 }}); 0",
                browser.get("S.tabs.groups[0].id")
            ));
            interface.until("document.querySelector('.group-card')");
            interface.until(IS_QUIET);
            assert_eq!(interface.eval(OUTSIDE), json!([]), "{panel}");
            interface.eval("FILES['panels.js'].closePanel(); 0");
        }
        browser.close();
    }
}

/// Nothing goes out of sight because the user moved it.
#[test]
fn a_folded_group_opens_for_the_tab_that_the_user_puts_in_it() {
    let site = site();
    for settings in layouts() {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let ids = three_tabs(&browser, &site);
        new_group(&browser, &ids[0], "Sea");
        let group = browser.get("S.tabs.groups[0].id");
        browser.send(
            "group",
            json!({ "action": "fold", "id": group, "folded": true }),
        );
        browser.until("S.tabs.groups[0].isFolded");
        browser.send(
            "group",
            json!({ "action": "move", "tab": ids[2], "group": group }),
        );
        browser.until("!S.tabs.groups[0].isFolded");
        browser.send("select-tab", json!({ "id": ids[1] }));
        browser.until(&format!("S.tabs.active === {}", ids[1]));
        let row = format!(
            "document.querySelector('.frame .tabs [data-tab=\"{}\"]')",
            ids[2]
        );
        browser.interface().until(&row);
        browser.close();
    }
}

#[test]
fn the_shortcut_makes_a_group_then_folds_it_and_the_palette_finds_it() {
    let site = site();
    for settings in layouts() {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let ids = three_tabs(&browser, &site);
        browser.run("group");
        let interface = browser.interface();
        interface.until("document.activeElement?.matches('.group-card input[type=text]')");
        interface.type_text("Sea");
        interface.click(".group-colours input:nth-child(3)");
        interface.click(".group-card [type=submit]");
        browser.until("S.tabs.groups[0]?.name === 'Sea' && S.tabs.groups[0].colour === 2");
        browser.run("group");
        browser.until("S.tabs.groups[0].isFolded");

        browser.send("select-tab", json!({ "id": ids[0] }));
        browser.until(&format!("S.tabs.active === {}", ids[0]));
        browser.run("palette");
        interface.until("document.activeElement?.matches('.palette input')");
        interface.type_text("sea");
        let found = "[...document.querySelectorAll('.palette [role=option]')].find((one) => one.querySelector('[data-colour]'))";
        interface.until(found);
        interface.eval(&format!("{found}.click(); 0"));
        browser.until(&format!(
            "!S.tabs.groups[0].isFolded && S.tabs.active === {}",
            ids[2]
        ));
        browser.close();
    }
}
