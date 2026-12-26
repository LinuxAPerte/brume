//! The panel of the site in front: its keyboard, its mouse, and when it goes away.

mod common;

use brume_native::{Choice, Id, MenuKey, Theme};
use common::Screen;
use serde_json::{Value, json};

fn page(changes: Value) -> Value {
    let mut page = json!({
        "kind": "page", "url": "https://www.sea.test/a", "site": "sea.test", "origin": "https://www.sea.test",
        "connection": "secure", "blocked": 3, "blockedHosts": [["b.test", 1], ["a.test", 2]],
        "permissions": { "camera": true },
    });
    common::merge(&mut page, changes);
    page
}

fn screen(size: (f64, f64), scale: f64, changes: Value) -> Screen {
    let state = json!({
        "page": page(changes), "settings": { "language": "english", "system": "windows", "blocker": true },
    });
    Screen::new(size, scale, Theme::Light, state)
}

fn open(size: (f64, f64)) -> Screen {
    let mut screen = screen(size, 1.0, json!({}));
    screen.interface.toggle_site();
    screen.interface.arrange();
    screen.interface.take_requests();
    screen
}

fn is_open(screen: &Screen) -> bool {
    screen.interface.part(Id::SiteFrame).is_some()
}

fn current(screen: &Screen) -> Option<Id> {
    let mut parts = screen.interface.parts();
    parts.find(|part| part.has_keyboard).map(|part| part.id)
}

fn set(list: &str, is_included: bool) -> Value {
    json!({ "cmd": "set-site", "site": "sea.test", "list": list, "included": is_included })
}

fn focus_page() -> Value {
    json!({ "cmd": "focus-page" })
}

#[test]
fn both_buttons_ask_for_the_panel_which_is_under_the_address() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let mut screen = screen((1280.0, 800.0), scale, json!({}));
        for button in [Id::Site, Id::Blocked] {
            assert_eq!(
                screen.click(button),
                [json!({ "cmd": "open", "panel": "site" })]
            );
        }
        screen.interface.toggle_site();
        screen.interface.arrange();
        let (panel, site) = (screen.area(Id::SiteFrame), screen.area(Id::Site));
        assert!((panel.left - site.left).abs() <= 8, "{panel:?} {site:?}");
        assert!(panel.top >= site.bottom && panel.top - site.bottom < (16.0 * scale) as i32);
    }
}

#[test]
fn a_switch_changes_the_site_and_loads_the_page_again_when_it_must() {
    let mut screen = open((1280.0, 1200.0));
    let reload = json!({ "cmd": "run", "action": "reload" });
    for (choice, asked) in [
        (
            Choice::Blocker,
            vec![set("unblocked", true), reload.clone()],
        ),
        (Choice::Turbo, vec![set("turbo", true), reload]),
        (Choice::Kept, vec![set("kept", true)]),
        (Choice::Veiled, vec![set("veiled", true)]),
    ] {
        assert_eq!(screen.click(Id::Choice(choice)), asked);
        assert!(is_open(&screen));
    }
    // What the switch shows is what Brume says, once it did it.
    let is_on = |screen: &Screen| {
        let part = screen.interface.part(Id::Choice(Choice::Kept));
        part.unwrap().is_selected
    };
    assert!(!is_on(&screen));
    screen.change("page", page(json!({ "kept": true })));
    assert!(is_on(&screen));
    assert_eq!(screen.click(Id::Choice(Choice::Kept)), [set("kept", false)]);
}

#[test]
fn what_the_site_was_given_can_be_taken_back() {
    let mut screen = open((1280.0, 1200.0));
    let answer = |allow: Value| {
        json!({
            "cmd": "set-permission", "origin": "https://www.sea.test", "permission": "camera", "allow": allow,
        })
    };
    assert_eq!(screen.click(Id::Permission(0)), [answer(json!(false))]);
    assert_eq!(screen.click(Id::ForgetPermission(0)), [answer(Value::Null)]);
}

#[test]
fn the_keyboard_goes_through_all_of_it_and_comes_back() {
    // Only a part of the panel fits: what has the keyboard is always in sight.
    let mut screen = open((1280.0, 420.0));
    assert_eq!(current(&screen), None);
    let mut seen = Vec::new();
    for _ in 0..8 {
        assert!(screen.interface.key(MenuKey::Next));
        screen.interface.arrange();
        let id = current(&screen).unwrap();
        let (frame, part) = (screen.area(Id::SiteFrame), screen.area(id));
        assert!(part.top >= frame.top && part.bottom <= frame.bottom, "{id}");
        assert!(part.bottom - part.top >= 20, "{id} is cut: {part:?}");
        seen.push(id);
    }
    let all = [
        Id::Choice(Choice::Blocker),
        Id::ShowHosts,
        Id::Choice(Choice::Turbo),
        Id::Choice(Choice::Kept),
        Id::Choice(Choice::Veiled),
        Id::Permission(0),
        Id::ForgetPermission(0),
        Id::Choice(Choice::Blocker),
    ];
    assert_eq!(seen, all);
    screen.interface.key(MenuKey::Previous);
    screen.interface.key(MenuKey::Previous);
    screen.interface.key(MenuKey::Enter);
    let asked = screen.interface.take_requests();
    assert_eq!((asked.len(), &asked[0]["allow"]), (1, &json!(false)));
    screen.interface.key(MenuKey::Close);
    screen.interface.arrange();
    assert_eq!(screen.interface.take_requests(), [focus_page()]);
    assert!(!is_open(&screen));
}

#[test]
fn the_blocked_addresses_are_shown_when_they_are_asked_for() {
    let hosts: Vec<Value> = (1..=40)
        .map(|count| json!([format!("{count}.test"), count]))
        .collect();
    let mut screen = screen((1280.0, 1200.0), 1.0, json!({ "blockedHosts": hosts }));
    screen.interface.toggle_site();
    screen.interface.arrange();
    assert!(screen.interface.part(Id::Host(0)).is_none());
    screen.click(Id::ShowHosts);
    // The one that was asked for most is the first.
    let name = |screen: &Screen, rank| screen.interface.part(Id::Host(rank)).unwrap().name.clone();
    assert_eq!(name(&screen, 0), "40.test, 40");
    let is_seen = |screen: &Screen, rank| {
        let area = screen.area(Id::Host(rank));
        area.bottom - area.top >= 20
    };
    assert!(is_seen(&screen, 0) && !is_seen(&screen, 39));
    screen.move_to(Id::Host(1));
    screen.interface.wheel_turned(100.0);
    screen.interface.arrange();
    assert!(!is_seen(&screen, 0) && is_seen(&screen, 39));
    screen.click(Id::ShowHosts);
    assert!(screen.interface.part(Id::Host(0)).is_none());
}

#[test]
fn a_press_outside_only_closes_it() {
    let mut screen = open((1280.0, 800.0));
    let (x, y) = screen.middle(Id::Reload);
    screen.interface.mouse_pressed(x, y);
    screen.interface.mouse_released(x, y);
    screen.interface.arrange();
    assert_eq!(screen.interface.take_requests(), [focus_page()]);
    assert!(!is_open(&screen));
}

/// What a page asks waits for the end: it would take the place of what the user is about to press.
#[test]
fn a_question_waits_for_the_end_of_the_panel() {
    let mut screen = open((1280.0, 800.0));
    let question = json!({
        "kind": "permission", "id": 7, "origin": "https://www.sea.test", "permission": "microphone",
    });
    screen.change("question", question);
    assert!(is_open(&screen) && screen.interface.part(Id::Question).is_none());
    assert!(screen.interface.is_busy() && screen.interface.has_keyboard());
    screen.interface.key(MenuKey::Close);
    screen.interface.arrange();
    assert!(!is_open(&screen) && screen.interface.part(Id::Question).is_some());
}

#[test]
fn it_goes_away_with_its_page() {
    let mut screen = open((1280.0, 800.0));
    screen.change("page", json!({ "kind": "new-tab" }));
    assert!(!is_open(&screen));
    // A new tab has no site.
    screen.interface.toggle_site();
    screen.interface.arrange();
    assert!(!is_open(&screen));
}

/// The user looks at a site, and the page goes to another one: a press was meant for the first.
#[test]
fn it_goes_away_when_the_page_is_of_another_site() {
    let mut screen = open((1280.0, 800.0));
    screen.change(
        "page",
        page(json!({ "url": "https://www.sea.test/b", "blocked": 0 })),
    );
    assert!(is_open(&screen));
    let other =
        json!({ "url": "https://evil.test/", "site": "evil.test", "origin": "https://evil.test" });
    screen.change("page", page(other));
    assert!(!is_open(&screen));
}

/// The full screen hides the button: the panel is then in the middle, and whole.
#[test]
fn it_is_in_the_middle_without_its_button() {
    let mut screen = open((1280.0, 800.0));
    let window = json!({ "fullscreen": true, "focused": true });
    screen.change("window", window);
    let panel = screen.area(Id::SiteFrame);
    assert!((panel.left + panel.right - 1280).abs() <= 4);
    assert!(panel.top > 100 && panel.bottom < 800);
}
