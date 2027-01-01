use serde_json::json;

use crate::{
    harness::{profile::Profile, wait_until},
    server::{Answer::*, Site},
};

const TITLES: &str = "S.tabs.list.map((tab) => tab.title).join()";

fn site() -> Site {
    Site::start(&[
        ("/a", Page("<title>A</title>")),
        ("/b", Page("<title>B</title>")),
        ("/c", Page("<title>C</title>")),
    ])
}

#[test]
fn tabs_move_close_and_come_back() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/a"));
    browser.open_tab(&site.url("/b"));
    browser.open_tab(&site.url("/c"));
    browser.until(&format!("{TITLES} === 'A,B,C'"));

    let ids = browser.get("S.tabs.list.map((tab) => tab.id)");
    browser.send("move-tab", json!({ "id": ids[2], "index": 0 }));
    assert_eq!(browser.get(TITLES), "C,A,B");
    browser.send("select-tab", json!({ "id": ids[0] }));
    assert_eq!(browser.get("S.page.title"), "A");
    browser.run("next-tab");
    assert_eq!(browser.get("S.page.title"), "B");
    browser.run("next-tab");
    assert_eq!(browser.get("S.page.title"), "C");

    assert_eq!(browser.get("S.tabs.canReopen"), false);
    browser.send("close-tab", json!({ "id": ids[0] }));
    browser.until(&format!("{TITLES} === 'C,B'"));
    browser.run("reopen-tab");
    browser.loaded(&site.url("/a"));
    browser.until(&format!("{TITLES} === 'C,A,B'"));
    assert_eq!(site.count("/a"), 2);
    assert_eq!(browser.get("S.tabs.canReopen"), false);

    // The window never stays without a tab.
    for _ in 0..3 {
        let count = browser.get("S.tabs.list.length");
        browser.run("close-tab");
        browser.until(&format!(
            "S.tabs.list.length < {count} || S.page.kind === 'new-tab'"
        ));
    }
    assert_eq!(
        browser.get("S.tabs.list.map((tab) => tab.kind)"),
        json!(["new-tab"])
    );
    browser.close();
}

/// The interface is only told what changed: a tab that did not change is named by its number.
#[test]
fn the_interface_knows_every_tab_after_each_change() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/a"));
    browser.open_tab(&site.url("/b"));
    browser.open_tab(&site.url("/c"));
    let ids = browser.get("S.tabs.list.map((tab) => tab.id)");
    let interface = browser.interface();
    let shows = |titles: &str| {
        browser.until(&format!("{TITLES} === '{titles}'"));
        interface.until(&format!(
            "[...document.querySelectorAll('[data-tab] .tab-title')].map((one) => one.textContent).join() === '{titles}'"
        ));
    };
    shows("A,B,C");
    browser.send("move-tab", json!({ "id": ids[2], "index": 0 }));
    shows("C,A,B");
    browser.page(&site.url("/c")).eval("document.title = 'New'");
    shows("New,A,B");
    browser.send("close-tab", json!({ "id": ids[0] }));
    shows("New,B");
    browser.open_tab(&site.url("/a"));
    shows("New,A,B");
    browser.close();
}

#[test]
fn a_new_tab_is_ready_for_typing() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let types = |letter: &str| {
        if browser.is_native() {
            browser.type_in_bars(letter, letter);
        } else {
            let typing = "document.activeElement.id === 'search-field'";
            browser.interface().until(typing);
        }
    };
    types("a");
    browser.open(&site.url("/a"));
    browser.run("new-tab");
    types("b");
    browser.close();
}

#[test]
fn the_layout_changes_without_a_restart() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    page.eval("window.isSame = true");
    let width = page.eval("innerWidth");
    let is_vertical = || {
        if !browser.is_native() {
            return browser.get("Boolean(document.querySelector('.is-vertical'))") == true;
        }
        // The first tab is beside the page, or above the address.
        let tab = format!("Tab({})", browser.get("S.tabs.active"));
        let top = |id: &str| browser.part(id).unwrap()["area"][1].as_i64();
        top(&tab) > top("Address")
    };
    assert!(is_vertical());

    browser.set("tabLayout", json!("horizontal"));
    wait_until("the tabs above", || !is_vertical());
    // The page takes the place of the list of tabs.
    page.until(&format!("innerWidth > {width}"));
    browser.set("tabLayout", json!("vertical"));
    wait_until("the tabs beside the page", is_vertical);
    page.until(&format!("innerWidth === {width}"));
    assert_eq!(page.eval("window.isSame"), true);
    assert_eq!(site.count("/a"), 1);
    browser.close();
}

#[test]
fn the_tab_in_use_stays_in_sight_when_the_tabs_go_to_the_top() {
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--web"]);
    for _ in 0..19 {
        browser.send("run", json!({ "action": "new-tab" }));
    }
    browser.until("S.tabs.list.length === 20 && S.tabs.active === S.tabs.list[19].id");
    browser.set("tabLayout", json!("horizontal"));
    browser.interface().until(
        "(() => {
            const [bar, tab] = ['.tab-strip .tabs', '.tab-strip .tab.is-active']
                .map((name) => document.querySelector(name)?.getBoundingClientRect());
            return tab && tab.left >= bar.left - 1 && tab.right <= bar.right + 1;
        })()",
    );
    browser.close();
}

#[test]
fn a_second_start_hands_its_address_over() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_at(&site.url("/a"));
    browser.loaded(&site.url("/a"));

    assert_eq!(browser.start_again(Some(&site.url("/b"))), Some(0));
    browser.loaded(&site.url("/b"));
    browser.until(&format!("{TITLES} === 'A,B'"));

    assert_eq!(browser.start_again(None), Some(0));
    browser.until("S.tabs.list.length === 3 && S.page.kind === 'new-tab'");
    browser.close();
}
