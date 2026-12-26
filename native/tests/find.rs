//! The search in the page.

mod common;

use brume_native::{FieldKey, Id, Theme};
use common::Screen;
use serde_json::{Value, json};

fn page(found: Value) -> Value {
    json!({ "page": {
        "tab": 2, "kind": "page", "url": "https://sea.test/", "painted": true, "found": found,
    } })
}

fn screen() -> Screen {
    let mut screen = Screen::new((1280.0, 700.0), 1.0, Theme::Light, page(Value::Null));
    screen.interface.open_find();
    screen.interface.arrange();
    screen.interface.take_requests();
    screen
}

fn found(screen: &mut Screen, found: Value) {
    let state = page(found);
    screen.change("page", state["page"].clone());
    screen.interface.take_requests();
}

fn enter(shift: bool) -> FieldKey {
    FieldKey::Enter {
        control: false,
        alt: false,
        shift,
    }
}

fn requests(screen: &mut Screen) -> Vec<Value> {
    screen.interface.arrange();
    let mut requests = screen.interface.take_requests();
    requests.retain(|request| request["cmd"] != "follow-bars");
    requests
}

#[test]
fn what_is_written_is_searched_and_enter_goes_on() {
    let mut screen = screen();
    let field = screen.interface.field().unwrap();
    assert_eq!(field.hint, "Rechercher dans la page");
    let place = screen.area(Id::Find);
    assert!(field.area.top > place.top && field.area.bottom < place.bottom);

    assert!(screen.interface.field_key(enter(false), ""));
    assert!(requests(&mut screen).is_empty(), "nothing is searched yet");
    screen.interface.typed("mer");
    let search = |term: &str, case: bool| json!({ "cmd": "find", "term": term, "matchCase": case });
    assert_eq!(requests(&mut screen), [search("mer", false)]);
    let turn = screen.interface.field().unwrap().turn;
    assert_eq!(turn, field.turn, "the text stays in the field");

    found(&mut screen, json!([2, 7]));
    assert_eq!(
        screen.interface.part(Id::FindResult).unwrap().name,
        "2 sur 7"
    );
    let next = |backwards: bool| json!({ "cmd": "find-next", "backwards": backwards });
    screen.interface.field_key(enter(false), "mer");
    screen.interface.field_key(enter(true), "mer");
    assert_eq!(requests(&mut screen), [next(false), next(true)]);
    assert_eq!(screen.click(Id::FindPrevious), [next(true)]);
    assert_eq!(screen.click(Id::FindNext), [next(false)]);
    assert_eq!(screen.click(Id::FindCase), [search("mer", true)]);
    assert!(screen.interface.part(Id::FindCase).unwrap().is_selected);
    assert!(
        screen.interface.field().is_some(),
        "the buttons leave the keyboard to the field"
    );
}

#[test]
fn nothing_found_is_said_and_the_buttons_are_off() {
    let mut screen = screen();
    screen.interface.typed("zzz");
    found(&mut screen, json!([0, 0]));
    assert_eq!(
        screen.interface.part(Id::FindResult).unwrap().name,
        "Aucun résultat"
    );
    assert!(!screen.interface.part(Id::FindNext).unwrap().is_enabled);
    assert!(screen.click(Id::FindNext).is_empty());
}

#[test]
fn the_bar_takes_its_place_from_the_page_also_in_full_screen() {
    let mut screen = screen();
    let with = screen.interface.page_area();
    let window = json!({ "fullscreen": true, "focused": true });
    screen.change("window", window);
    assert_eq!(screen.interface.page_area().top, 50);
    assert_eq!(screen.interface.page_area().left, 0);
    screen.change("window", json!({ "fullscreen": false, "focused": true }));
    requests(&mut screen);

    assert!(screen.interface.field_key(FieldKey::Escape, ""));
    assert_eq!(requests(&mut screen), [json!({ "cmd": "find-stop" })]);
    assert_eq!(screen.interface.page_area().top, with.top - 50);
    assert!(screen.interface.field().is_none());
}

/// A click in the page leaves the bar there. A click on its field goes back to the text.
#[test]
fn the_field_can_be_left_and_used_again() {
    let mut screen = screen();
    screen.interface.typed("mer");
    screen.interface.stop_typing();
    requests(&mut screen);
    assert!(screen.interface.field().is_none());
    assert_eq!(screen.interface.part(Id::Find).unwrap().value, "mer");
    screen.click(Id::Find);
    assert_eq!(screen.interface.field().unwrap().text, "mer");

    // The address takes the same field, then gives it back.
    screen.interface.start_typing();
    assert_eq!(screen.interface.field().unwrap().text, "https://sea.test/");
    screen.interface.open_find();
    assert_eq!(screen.interface.field().unwrap().text, "mer");
}

#[test]
fn the_search_ends_with_the_page() {
    let stop = json!({ "cmd": "find-stop" });
    let mut screen = screen();
    screen.change(
        "tabs",
        json!({ "active": 3, "list": [{ "id": 3, "kind": "page" }] }),
    );
    assert!(requests(&mut screen).contains(&stop));
    assert!(screen.interface.part(Id::Find).is_none());

    screen.interface.open_find();
    let problem = json!({ "kind": "page", "problem": { "kind": "load", "error": "x" } });
    screen.change("page", problem);
    assert!(requests(&mut screen).contains(&stop));
}

/// In a small window everything stays inside, and nothing is over something else.
#[test]
fn the_bar_fits_in_a_small_window() {
    for width in [420.0, 640.0, 900.0] {
        let mut screen = Screen::new((width, 500.0), 1.0, Theme::Dark, page(json!([1, 2])));
        screen.interface.open_find();
        screen.interface.typed("mer");
        screen.interface.arrange();
        let ids = [
            Id::Find,
            Id::FindResult,
            Id::FindPrevious,
            Id::FindNext,
            Id::FindCase,
            Id::CloseFind,
        ];
        let areas = ids.map(|id| screen.area(id));
        for pair in areas.windows(2) {
            assert!(pair[0].right <= pair[1].left, "{width}: {areas:?}");
        }
        assert!(areas[5].right <= width as i32, "{width}: {areas:?}");
    }
}
