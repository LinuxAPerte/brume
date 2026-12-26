//! What a screen reader hears of the tabs, where the others look at the icons.

mod common;

use brume_native::{Id, Theme};
use common::Screen;
use serde_json::json;

fn names(language: &str, is_collapsed: bool) -> Vec<String> {
    let tab = |id: u32, state: serde_json::Value| {
        let mut tab = json!({ "id": id, "kind": "page", "title": format!("Page {id}"), "url": "https://sea.test/" });
        common::merge(&mut tab, state);
        tab
    };
    let list = [
        tab(1, json!({ "asking": true })),
        tab(2, json!({ "waiting": true })),
        tab(3, json!({ "asking": true, "waiting": true })),
        tab(4, json!({ "sleep": "closed", "gaveMemory": true })),
        tab(5, json!({ "sleep": "closed" })),
        tab(6, json!({ "veiled": true, "waiting": true })),
    ];
    let changes = json!({
        "tabs": { "list": list, "active": 1 },
        "settings": { "language": language, "sidebarCollapsed": is_collapsed },
    });
    let screen = Screen::new((1280.0, 700.0), 1.0, Theme::Light, changes);
    let name = |id| screen.interface.part(Id::Tab(id)).unwrap().name.clone();
    (1..=6).map(name).collect()
}

#[test]
fn a_tab_says_what_its_icon_shows() {
    for is_collapsed in [false, true] {
        assert_eq!(
            names("english", is_collapsed),
            [
                // The question of the page in front is on the screen.
                "Page 1",
                "Page 2, Not loaded yet",
                "Page 3, Not loaded yet, This tab is waiting for an answer",
                "Page 4, Put away: the computer was short of memory. A click opens the page again.",
                "Page 5",
                "Hidden page",
            ]
        );
    }
    let french = names("french", false);
    assert!(french[1].starts_with("Page 2, ") && !french[1].contains("Not"));
}
