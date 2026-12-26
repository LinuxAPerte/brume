//! The field where an address is typed goes away with what held it.

mod common;

use brume_native::{FieldKey, Id, MenuKey, Theme};
use common::Screen;
use serde_json::{Value, json};

fn screen(kind: &str) -> Screen {
    let state = json!({
        "tabs": { "active": 1, "list": [{ "id": 1, "kind": kind }] },
        "page": page(kind, "https://sea.test/"),
        "window": { "focused": true },
    });
    let mut screen = Screen::new((1280.0, 800.0), 1.0, Theme::Light, state);
    screen.interface.start_typing();
    screen.interface.arrange();
    screen.interface.take_requests();
    screen
}

fn page(kind: &str, url: &str) -> Value {
    json!({ "kind": kind, "url": url, "painted": true })
}

#[test]
fn a_page_that_comes_in_a_new_tab_gets_the_keyboard() {
    let mut screen = screen("new-tab");
    assert!(screen.interface.field().is_some() && screen.interface.is_busy());
    screen.interface.take_requests();
    screen.change("page", page("page", "https://port.test/"));
    assert!(screen.interface.part(Id::Address).is_some());
    assert!(screen.interface.field().is_none() && !screen.interface.is_busy());
    let requests = screen.interface.take_requests();
    assert!(requests.contains(&json!({ "cmd": "focus-page" })));
}

/// The end of a word is never for the page: the address bar goes on with it.
#[test]
fn what_is_typed_in_a_new_tab_goes_on_in_the_address_bar() {
    let mut screen = screen("new-tab");
    screen.interface.typed("se");
    screen.interface.arrange();
    let turn = screen.interface.field().unwrap().turn;
    screen.interface.take_requests();
    screen.change("page", page("page", "https://port.test/"));
    assert_eq!(
        screen.interface.field().unwrap().turn,
        turn,
        "the same text"
    );
    assert!(screen.interface.part(Id::Result(0)).is_some());
    assert!(!asks_for_the_page(&mut screen));
}

/// A page can open a window, or close its own, as soon as it hears the Ctrl of Ctrl+L.
#[test]
fn another_tab_never_takes_what_is_typed() {
    for (kind, text) in [("page", "sea"), ("page", ""), ("new-tab", "sea")] {
        let mut screen = screen(kind);
        if !text.is_empty() {
            screen.interface.typed(text);
            screen.interface.arrange();
        }
        let turn = screen.interface.field().unwrap().turn;
        come_in_front(&mut screen);
        let field = screen.interface.field().unwrap();
        assert_eq!(field.turn == turn, !text.is_empty(), "the text is kept");
        assert!(!text.is_empty() || field.text == "https://port.test/");
        assert!(screen.interface.is_busy() && !asks_for_the_page(&mut screen));
    }
}

#[test]
fn the_palette_stays_when_another_tab_comes() {
    let mut screen = screen("page");
    screen.interface.open_palette();
    screen.interface.arrange();
    come_in_front(&mut screen);
    assert!(screen.interface.field().is_some() && !asks_for_the_page(&mut screen));
}

/// What was written is of no use any more, and the hand does not know it yet.
#[test]
fn the_end_of_a_word_is_for_nobody_when_its_place_is_gone() {
    let form = |screen: &mut Screen| screen.interface.toggle_form(None);
    let find = |screen: &mut Screen| screen.interface.open_find();
    let question = |screen: &mut Screen| {
        screen.interface.leave_all();
        let question = json!({ "kind": "dialog", "id": 1, "dialog": "prompt", "message": "Name?", "origin": "https://sea.test", "text": "", "canSilence": false });
        screen.change("question", question);
    };
    for (name, open) in [
        ("form", form as fn(&mut Screen)),
        ("find", find),
        ("question", question),
    ] {
        let mut screen = screen("page");
        open(&mut screen);
        screen.interface.arrange();
        assert!(screen.interface.field().is_some(), "{name}");
        screen.interface.receive("question", Value::Null).unwrap();
        come_in_front(&mut screen);
        assert!(screen.interface.field().is_none() && screen.interface.has_keyboard());
        assert!(!screen.interface.is_busy(), "a question can come");
        let requests = screen.interface.take_requests();
        assert!(
            !requests.contains(&json!({ "cmd": "focus-page" })),
            "{name} {requests:?}"
        );
        assert!(screen.interface.key(MenuKey::Down) && !asks_for_the_page(&mut screen));
        assert!(screen.interface.key(MenuKey::Close) && asks_for_the_page(&mut screen));
        assert!(!screen.interface.has_keyboard());
    }
}

#[test]
fn the_user_who_goes_to_another_tab_gives_it_the_keyboard() {
    for kind in ["page", "new-tab"] {
        let mut screen = screen(kind);
        screen.interface.typed("sea");
        screen.interface.arrange();
        screen.interface.leave_all();
        come_in_front(&mut screen);
        assert!(screen.interface.field().is_none() && !screen.interface.has_keyboard());
    }
}

fn come_in_front(screen: &mut Screen) {
    screen.interface.take_requests();
    let list = json!([{ "id": 1, "kind": "page" }, { "id": 2, "kind": "page" }]);
    let (interface, tabs) = (&mut screen.interface, json!({ "active": 2, "list": list }));
    interface.receive("tabs", tabs).unwrap();
    screen.change("page", page("page", "https://port.test/"));
}

fn asks_for_the_page(screen: &mut Screen) -> bool {
    let requests = screen.interface.take_requests();
    requests.contains(&json!({ "cmd": "focus-page" }))
}

/// Nothing would ever be asked again: a question waits for the end of what is typed.
#[test]
fn the_full_screen_ends_what_is_typed_in_the_address_bar() {
    let mut screen = screen("page");
    let full = json!({ "focused": true, "fullscreen": true });
    screen.change("window", full);
    assert!(!screen.interface.is_busy());
    let requests = screen.interface.take_requests();
    assert!(requests.contains(&json!({ "cmd": "focus-page" })));
}

#[test]
fn a_page_that_arrives_leaves_what_is_typed_in_the_address_bar() {
    let mut screen = screen("page");
    screen.interface.typed("se");
    screen.change("page", page("page", "https://port.test/"));
    assert!(screen.interface.field().is_some());
    assert!(screen.interface.field_key(FieldKey::Escape, "se"));
    screen.interface.arrange();
    assert_eq!(screen.interface.field().unwrap().text, "https://port.test/");
}
