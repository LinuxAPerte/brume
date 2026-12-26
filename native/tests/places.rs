//! Everything is where the web interface puts it. The places come from its own page, read in Chromium.

mod common;

use brume_native::{Id, Rect, Theme};
use common::Screen;
use serde_json::{Value, json};

#[test]
fn the_places_are_those_of_the_web_interface() {
    let known: Value = serde_json::from_str(include_str!("states/places.json")).unwrap();
    let mut count = 0;
    for (name, case) in known.as_object().unwrap() {
        let number = |key: &str| case[key].as_f64().unwrap();
        let scale = number("scale");
        let size = (number("width"), number("height"));
        let screen = Screen::new(size, scale, Theme::Light, case["changes"].clone());
        for (part, place) in case["places"].as_object().unwrap() {
            let edge = |index: usize| (place[index].as_f64().unwrap() * scale).round() as i32;
            let expected = Rect::new(edge(0), edge(1), edge(2), edge(3));
            let found = screen.area(id(part));
            let gaps = [
                found.left - expected.left,
                found.top - expected.top,
                found.right - expected.right,
                found.bottom - expected.bottom,
            ];
            // The engine keeps its lengths in parts of 1/64: a half can be rounded to the other side.
            assert!(
                gaps.iter().all(|gap| gap.abs() <= 1),
                "{name}: {part} is at {found:?}, not {expected:?}"
            );
            count += 1;
        }
    }
    assert!(count > 60, "only {count} places");
}

fn id(name: &str) -> Id {
    let (kind, number) = name.split_once(' ').unwrap_or((name, "0"));
    let number = number.parse().unwrap();
    match kind {
        "tab" => Id::Tab(number),
        "close-tab" => Id::CloseTab(number),
        "mute-tab" => Id::MuteTab(number),
        "new-tab" => Id::NewTab,
        "collapse" => Id::Collapse,
        "back" => Id::Back,
        "forward" => Id::Forward,
        "reload" => Id::Reload,
        "site" => Id::Site,
        "address" => Id::Address,
        "zoom" => Id::Zoom,
        "blocked" => Id::Blocked,
        "bookmark" => Id::Bookmark,
        "veil" => Id::Veil,
        "mullvad" => Id::Mullvad,
        "downloads" => Id::Downloads,
        "menu" => Id::Menu,
        "minimize" => Id::Minimize,
        "maximize" => Id::Maximize,
        "close" => Id::Close,
        _ => panic!("{name}"),
    }
}

#[test]
fn the_page_has_what_the_bars_leave() {
    let page = |changes: Value| {
        let screen = Screen::new((1280.0, 560.0), 1.0, Theme::Light, changes);
        screen.interface.page_area()
    };
    assert_eq!(page(json!({})), Rect::new(0, 94, 1280, 560));
    let vertical = json!({ "settings": { "tabLayout": "vertical" } });
    assert_eq!(page(vertical), Rect::new(242, 50, 1280, 560));
    let full = json!({ "window": { "fullscreen": true } });
    assert_eq!(page(full), Rect::new(0, 0, 1280, 560));
}
