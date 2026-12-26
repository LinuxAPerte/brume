//! The panel that fills a page with a saved password: when it fills, and when it goes away.

mod common;

use brume_native::{Id, MenuKey, Theme};
use common::Screen;
use serde_json::{Value, json};

const SEA: &str = "https://sea.test";

fn page(origin: &str) -> Value {
    json!({ "kind": "page", "url": format!("{origin}/a"), "origin": origin, "site": "sea.test", "connection": "secure" })
}

/// So many accounts of the site, and one of another.
fn vault(count: u32) -> Value {
    let mut logins: Vec<_> = (1..=count)
        .map(|id| json!({ "id": id, "origin": SEA, "username": format!("person-{id}@mail.test") }))
        .collect();
    logins.push(json!({ "id": 99, "origin": "https://bank.test", "username": "ada" }));
    json!({ "logins": logins })
}

/// The window is in front, and the panel was drawn at this time.
fn open(size: (f64, f64), count: u32, time: u64) -> Screen {
    let state = json!({
        "page": page(SEA), "vault": vault(count), "window": { "focused": true },
        "settings": { "language": "english", "system": "windows", "blocker": true },
    });
    let mut screen = Screen::new(size, 1.0, Theme::Light, state);
    screen.interface.set_time(time);
    screen.interface.toggle_accounts();
    screen.interface.arrange();
    screen.interface.drawn(true);
    screen.interface.take_requests();
    screen
}

fn is_open(screen: &Screen) -> bool {
    screen.interface.part(Id::AccountsFrame).is_some()
}

fn current(screen: &Screen) -> Option<Id> {
    let mut parts = screen.interface.parts();
    parts.find(|part| part.has_keyboard).map(|part| part.id)
}

fn fill(id: u32) -> Value {
    json!({ "cmd": "vault", "action": "fill", "id": id })
}

fn focus_page() -> Value {
    json!({ "cmd": "focus-page" })
}

fn click(screen: &mut Screen, (x, y): (i32, i32), time: u64) -> Vec<Value> {
    screen.interface.set_time(time);
    screen.interface.mouse_pressed(x, y);
    screen.interface.arrange();
    screen.interface.mouse_released(x, y);
    screen.interface.arrange();
    screen.interface.take_requests()
}

fn moves(screen: &mut Screen, (x, y): (i32, i32), time: u64) {
    screen.interface.set_time(time);
    screen.interface.mouse_moved(x, y);
    screen.interface.arrange();
}

#[test]
fn its_button_asks_for_it_and_it_ends_where_the_address_ends() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let state = json!({ "page": page(SEA), "vault": vault(2) });
        let mut screen = Screen::new((1280.0, 800.0), scale, Theme::Dark, state);
        assert_eq!(
            screen.click(Id::Logins),
            [json!({ "cmd": "open", "panel": "logins" })]
        );
        screen.interface.toggle_accounts();
        screen.interface.arrange();
        let (panel, address) = (screen.area(Id::AccountsFrame), screen.area(Id::Bookmark));
        assert!(panel.right > address.left && panel.right <= address.right + (16.0 * scale) as i32);
        assert!(panel.top >= address.bottom);
        assert!(screen.interface.part(Id::Account(99)).is_none());
    }
}

#[test]
fn a_click_that_was_on_its_way_fills_nothing() {
    let mut screen = open((1280.0, 800.0), 3, 10_000);
    let place = screen.middle(Id::Account(2));
    for time in [10_000, 10_100, 10_499, 15_000] {
        // The system says where the mouse is, although nobody moved it.
        moves(&mut screen, place, time);
        assert!(click(&mut screen, place, time).is_empty(), "at {time}");
        assert!(is_open(&screen));
    }
    moves(&mut screen, (place.0 + 20, place.1), 17_000);
    moves(&mut screen, (place.0, place.1), 17_010);
    assert_eq!(click(&mut screen, place, 17_020), [fill(2)]);
    assert!(!is_open(&screen));
    // The page has its answer: a second click does not reach the same account.
    assert!(!click(&mut screen, place, 20_000).contains(&fill(2)));
}

#[test]
fn a_key_that_is_held_down_fills_nothing() {
    let mut screen = open((1280.0, 800.0), 3, 10_000);
    screen.interface.key(MenuKey::Down);
    screen.interface.arrange();
    for time in (10_000..14_000).step_by(100) {
        screen.interface.set_time(time);
        screen.interface.key(MenuKey::Enter);
        screen.interface.arrange();
        assert!(screen.interface.take_requests().is_empty(), "at {time}");
    }
    screen.interface.set_time(16_000);
    screen.interface.key(MenuKey::Enter);
    assert_eq!(screen.interface.take_requests(), [fill(1)]);
}

#[test]
fn the_keyboard_goes_through_the_accounts_which_stay_in_sight() {
    let mut screen = open((1280.0, 500.0), 20, 10_000);
    assert_eq!(current(&screen), None);
    let mut seen = Vec::new();
    for _ in 0..21 {
        assert!(screen.interface.key(MenuKey::Next));
        screen.interface.arrange();
        let id = current(&screen).unwrap();
        let (frame, line) = (screen.area(Id::AccountsFrame), screen.area(id));
        assert!(line.top >= frame.top && line.bottom <= frame.bottom, "{id}");
        assert!(line.bottom - line.top >= 32, "{id} is cut: {line:?}");
        seen.push(id);
    }
    let all: Vec<_> = (1..=20).chain([1]).map(Id::Account).collect();
    assert_eq!(seen, all);
    screen.interface.key(MenuKey::Previous);
    screen.interface.arrange();
    assert_eq!(current(&screen), Some(Id::Account(20)));
    screen.interface.key(MenuKey::Close);
    screen.interface.arrange();
    assert!(!is_open(&screen));
    assert_eq!(screen.interface.take_requests(), [focus_page()]);
}

#[test]
fn a_page_that_goes_elsewhere_closes_the_panel() {
    // The bank has an account too: its line could come under the same click.
    for other in [
        "https://bank.test",
        "http://sea.test",
        "https://sea.test:81",
    ] {
        let mut screen = open((1280.0, 800.0), 3, 10_000);
        screen.interface.key(MenuKey::Down);
        screen.interface.set_time(20_000);
        screen.change("page", page(other));
        assert!(!is_open(&screen), "{other}");
        assert_eq!(screen.interface.take_requests(), [focus_page()]);
        assert!(!screen.interface.key(MenuKey::Enter));
    }
    // Another page of the same site changes nothing.
    let mut screen = open((1280.0, 800.0), 3, 10_000);
    let mut same = page(SEA);
    same["url"] = json!("https://sea.test/b");
    screen.change("page", same);
    assert!(is_open(&screen));
    // The last account of the site was deleted in the settings of another window.
    screen.change("vault", json!({ "logins": [] }));
    assert!(!is_open(&screen));
}

#[test]
fn a_click_elsewhere_closes_the_panel_and_its_button_too() {
    let mut screen = open((1280.0, 800.0), 3, 10_000);
    click(&mut screen, (200, 600), 10_100);
    assert!(!is_open(&screen));
    let mut screen = open((1280.0, 800.0), 3, 10_000);
    screen.interface.toggle_accounts();
    screen.interface.arrange();
    assert!(!is_open(&screen));
    assert_eq!(screen.interface.take_requests(), [focus_page()]);
}

#[test]
fn two_long_names_that_differ_by_their_end_are_both_whole() {
    let mut screen = open((1280.0, 800.0), 1, 10_000);
    let long = |end: &str| format!("a.name.that.is.much.longer.than.its.line.{end}@mail.test");
    let login = |id: u32, name: String| json!({ "id": id, "origin": SEA, "username": name });
    let logins = json!([
        login(1, "ada".into()),
        login(2, long("home")),
        login(3, long("work"))
    ]);
    screen.change("vault", json!({ "logins": logins }));
    let height = |id| {
        let area = screen.area(Id::Account(id));
        area.bottom - area.top
    };
    assert_eq!((height(1), height(2), height(3)), (32, 52, 52));
}

#[test]
fn it_is_in_the_middle_without_its_button() {
    let mut screen = open((1280.0, 800.0), 3, 10_000);
    screen.change("window", json!({ "focused": true, "fullscreen": true }));
    let area = screen.area(Id::AccountsFrame);
    assert!(((area.left + area.right) / 2 - 640).abs() <= 2, "{area:?}");
}
