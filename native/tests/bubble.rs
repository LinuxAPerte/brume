//! The bar of a bubble, and the notice of the full screen.

mod common;

use brume_native::{Id, Theme};
use common::Screen;
use serde_json::{Value, json};

fn page(bubble: Value) -> Value {
    json!({ "page": {
        "tab": 2, "kind": "page", "url": "https://sea.test/", "painted": true, "bubble": bubble,
    } })
}

fn screen(changes: Value) -> Screen {
    Screen::new((1280.0, 700.0), 1.0, Theme::Light, changes)
}

fn name(screen: &Screen, id: Id) -> String {
    screen.interface.part(id).unwrap().name.clone()
}

#[test]
fn the_wire_of_a_bubble_is_cut_with_its_button() {
    let mut screen = screen(page(json!({ "cut": false, "refused": [] })));
    let text = name(&screen, Id::Bubble);
    assert!(text.starts_with("Bulle. Le fil se coupe"), "{text}");
    let cut = json!({ "cmd": "run", "action": "cut-wire" });
    assert_eq!(screen.click(Id::CutWire), [cut]);

    let refused = json!([
        ["one.test", 2],
        ["two.test", 1],
        ["three.test", 1],
        ["four.test", 3]
    ]);
    let state = page(json!({ "cut": true, "refused": refused }));
    screen.change("page", state["page"].clone());
    assert_eq!(
        name(&screen, Id::Bubble),
        "Fil coupé. Refusé\u{a0}: one.test, two.test, three.test, … (7)"
    );
    assert!(screen.interface.part(Id::CutWire).is_none(), "it is done");
}

/// The page is right under the bar, and the bar is there with the first drawing: nothing moves afterwards.
#[test]
fn the_bar_of_a_bubble_takes_its_place_from_the_page() {
    let without = screen(page(Value::Null)).interface.page_area();
    let with = screen(page(json!({ "cut": false, "refused": [] }))).interface;
    assert_eq!(with.page_area().top, without.top + 54);
    assert_eq!(with.page_area().bottom, without.bottom);
}

/// The light only runs when somebody uses the window.
#[test]
fn the_light_of_the_wire_stops_when_nobody_is_there() {
    let mut screen = screen(page(json!({ "cut": false, "refused": [] })));
    let mut changes_at = |time| {
        screen.interface.take_changes();
        screen.interface.set_time(time);
        screen.interface.arrange();
        !screen.interface.take_changes().is_empty()
    };
    assert!(changes_at(400));
    changes_at(20_000);
    assert!(!changes_at(20_400));
}

fn full(notice: &Value) -> Value {
    json!({ "window": { "fullscreen": true, "notice": notice } })
}

#[test]
fn the_notice_of_the_full_screen_names_the_site_that_brume_knows() {
    let notice = json!({ "id": 3, "byPage": true, "site": "sea.test", "isShown": false });
    let mut screen = screen(full(&notice));
    assert_eq!(
        name(&screen, Id::Fullscreen),
        "sea.test est en plein écran — appuyez sur Échap pour quitter"
    );
    assert_eq!(screen.interface.notice(), Some(3));
    let place = screen.interface.panel_area().unwrap();
    let whole = screen.interface.page_area();
    assert_eq!(
        (whole.width(), whole.height()),
        (1280, 700),
        "no bar is left"
    );
    assert!((place.left + place.right - 1280).abs() <= 6, "{place:?}");
    assert!(
        !screen.interface.is_panel_used(),
        "the page keeps the mouse"
    );

    screen.change("window", full(&Value::Null)["window"].clone());
    assert!(screen.interface.panel_area().is_none());
}

/// The end of a long name says whose site it is.
#[test]
fn a_long_site_is_whole_in_the_notice_of_the_full_screen() {
    let site = format!("{}.sea.test", "a".repeat(180));
    let notice = json!({ "id": 1, "byPage": true, "site": site, "isShown": false });
    let screen = screen(full(&notice));
    let place = screen.interface.panel_area().unwrap();
    assert!(place.left >= 0 && place.right <= 1280, "{place:?}");
    assert!(place.height() > 60, "it goes on another line");
}

/// A menu that the user opens in the meantime does not hide it.
#[test]
fn a_menu_and_the_notice_of_the_full_screen_are_there_together() {
    let notice = json!({ "id": 1, "byPage": false, "site": null, "isShown": true });
    let mut screen = screen(full(&notice));
    let alone = screen.interface.panel_area().unwrap();
    let menu = json!({
        "inPage": true, "target": { "x": 400, "y": 300 }, "opensLink": false,
        "items": [{ "name": "reload", "command": 11, "enabled": true }],
    });
    screen.change("menu", menu);
    let both = screen.interface.panel_area().unwrap();
    assert!(both.bottom > alone.bottom);
    assert_eq!(both.top, alone.top);
    assert!(screen.interface.is_panel_used());
    assert_eq!(
        name(&screen, Id::Fullscreen),
        "Appuyez sur F11 pour quitter le plein écran"
    );
}
