//! The buttons that give something to a page, under a click that is already on its way.

mod common;

use brume_native::{Id, Theme};
use common::Screen;
use serde_json::{Value, json};

fn blocked(address: &str) -> Value {
    json!({ "blockedWindow": address })
}

fn screen() -> Screen {
    Screen::new((1280.0, 700.0), 1.0, Theme::Light, json!({}))
}

/// The page asks for a window at this time.
fn appears(screen: &mut Screen, page: Value, time: u64) {
    screen.interface.set_time(time);
    let mut state =
        json!({ "tab": 2, "kind": "page", "url": "https://sea.test/", "painted": true });
    common::merge(&mut state, page);
    screen.change("page", state);
}

/// A whole click at this time and at this place.
fn click(screen: &mut Screen, (x, y): (i32, i32), time: u64) -> Vec<Value> {
    screen.interface.set_time(time);
    screen.interface.mouse_pressed(x, y);
    screen.interface.arrange();
    screen.interface.mouse_released(x, y);
    screen.interface.arrange();
    let mut requests = screen.interface.take_requests();
    requests.retain(|request| request["cmd"] != "follow-bars");
    requests
}

fn moves(screen: &mut Screen, (x, y): (i32, i32), time: u64) {
    screen.interface.set_time(time);
    screen.interface.mouse_moved(x, y);
    screen.interface.arrange();
}

fn opened() -> Value {
    json!({ "cmd": "open-blocked-window", "open": true, "address": WINDOW })
}

const WINDOW: &str = "https://pub.test/x";

#[test]
fn a_click_on_its_way_gives_nothing() {
    let mut screen = screen();
    appears(&mut screen, blocked(WINDOW), 10_000);
    let place = screen.middle(Id::OpenBlocked);
    for time in [10_000, 10_100, 10_499, 10_500, 15_000] {
        // The system says where the mouse is, although nobody moved it.
        moves(&mut screen, place, time);
        assert!(click(&mut screen, place, time).is_empty(), "at {time}");
    }
    // Somebody holds the mouse. A hand that clicks shakes a little: this is not enough.
    moves(&mut screen, (place.0 + 7, place.1), 20_000);
    assert!(click(&mut screen, place, 20_100).is_empty());
    // After a click that came too early, the button waits longer.
    moves(&mut screen, (place.0 + 8, place.1), 21_550);
    assert!(click(&mut screen, place, 21_599).is_empty());
    moves(&mut screen, (place.0 + 8, place.1), 23_050);
    assert_eq!(click(&mut screen, place, 23_099), [opened()]);
}

#[test]
fn a_button_waits_even_under_a_mouse_that_moves() {
    let mut screen = screen();
    appears(&mut screen, blocked(WINDOW), 10_000);
    let (x, y) = screen.middle(Id::OpenBlocked);
    for step in 0..9 {
        moves(&mut screen, (x + step, y), 10_000 + step as u64 * 50);
    }
    assert!(click(&mut screen, (x, y), 10_499).is_empty());
    // Pressed too early, then released later: it is the same click.
    screen.interface.mouse_pressed(x, y);
    screen.interface.set_time(10_600);
    screen.interface.mouse_released(x, y);
    assert!(
        screen
            .interface
            .take_requests()
            .iter()
            .all(|request| request["cmd"] == "follow-bars")
    );
    let mut other = self::screen();
    appears(&mut other, blocked(WINDOW), 10_000);
    moves(&mut other, (x, y), 10_100);
    moves(&mut other, (x + 8, y), 10_200);
    assert_eq!(click(&mut other, (x, y), 10_500), [opened()]);
}

/// Everything that makes it another button starts again: its place, and what it is about.
#[test]
fn a_button_that_changes_waits_again() {
    let sealed = |host: &str| json!({ "sealed": [{ "host": host, "kind": "email", "count": 1 }] });
    let allow = |host: &str| json!({ "cmd": "answer-sealed", "allow": host, "kind": "email" });
    let mut screen = screen();
    appears(&mut screen, sealed("one.test"), 10_000);
    let (x, y) = screen.middle(Id::AllowSealed);
    moves(&mut screen, (x, y), 10_600);
    moves(&mut screen, (x + 8, y), 10_700);
    // The same place, the same size, another site.
    appears(&mut screen, sealed("two.test"), 11_000);
    assert_eq!(screen.middle(Id::AllowSealed), (x, y));
    assert!(click(&mut screen, (x, y), 11_100).is_empty());
    moves(&mut screen, (x + 8, y), 11_600);

    let both = json!({
        "sealed": [{ "host": "two.test", "kind": "email", "count": 1 }], "blockedWindow": WINDOW,
    });
    appears(&mut screen, both, 12_500);
    // This one did not change: it does not wait again.
    assert_eq!(click(&mut screen, (x, y), 12_600), [allow("two.test")]);
    let former = screen.middle(Id::OpenBlocked);
    appears(&mut screen, blocked(WINDOW), 13_000);
    let place = screen.middle(Id::OpenBlocked);
    assert_ne!(place, former, "it took the place of the other");
    moves(&mut screen, place, 13_100);
    moves(&mut screen, (place.0 + 8, place.1), 13_200);
    assert!(click(&mut screen, place, 13_300).is_empty());
    moves(&mut screen, (place.0 + 8, place.1), 13_400);
    assert_eq!(click(&mut screen, place, 14_800), [opened()]);
}

/// The number of requests is not what the button is about: a site that never stops would keep the user from answering.
#[test]
fn a_site_that_tries_again_does_not_start_the_wait_again() {
    let sealed =
        |count: u64| json!({ "sealed": [{ "host": "one.test", "kind": "email", "count": count }] });
    let mut screen = screen();
    appears(&mut screen, sealed(1), 10_000);
    let (x, y) = screen.middle(Id::AllowSealed);
    moves(&mut screen, (x, y), 10_050);
    for count in 2..=9 {
        appears(&mut screen, sealed(count), 10_000 + count * 100);
    }
    moves(&mut screen, (x + 8, y), 10_950);
    let allow = json!({ "cmd": "answer-sealed", "allow": "one.test", "kind": "email" });
    assert_eq!(click(&mut screen, (x, y), 11_000), [allow]);
}

/// Without a mouse there is nothing to wait for but the time.
#[test]
fn the_keyboard_and_the_screen_readers_only_wait() {
    let mut screen = screen();
    appears(&mut screen, blocked(WINDOW), 10_000);
    let mut use_it = |time| {
        screen.interface.set_time(time);
        assert!(screen.interface.use_part(|part| part.id == Id::OpenBlocked));
        let requests = screen.interface.take_requests();
        requests.contains(&opened())
    };
    // A key that is held down repeats itself.
    for time in [10_600, 11_600, 11_640, 12_000, 13_499] {
        assert!(!use_it(time), "at {time}");
    }
    assert!(use_it(15_000));
}

/// A page can make its user come back to the window with a click.
#[test]
fn a_window_that_comes_back_starts_again() {
    let window =
        |focused: bool| json!({ "focused": focused, "maximized": false, "fullscreen": false });
    let behind = || {
        let mut screen = screen();
        appears(&mut screen, blocked(WINDOW), 10_000);
        let (x, y) = screen.middle(Id::OpenBlocked);
        moves(&mut screen, (x, y), 10_100);
        moves(&mut screen, (x + 8, y), 10_200);
        screen.interface.set_time(11_000);
        screen.change("window", window(false));
        (screen, (x, y))
    };
    // The click that brings the window back comes before the news of it.
    let (mut screen, place) = behind();
    assert!(click(&mut screen, place, 11_900).is_empty());

    let (mut screen, (x, y)) = behind();
    screen.interface.set_time(12_000);
    screen.change("window", window(true));
    assert!(
        click(&mut screen, (x, y), 12_600).is_empty(),
        "the mouse did not move since"
    );
    let (mut screen, (x, y)) = behind();
    screen.interface.set_time(12_000);
    screen.change("window", window(true));
    moves(&mut screen, (x, y), 12_100);
    moves(&mut screen, (x + 8, y), 12_200);
    assert_eq!(click(&mut screen, (x, y), 12_500), [opened()]);
}

/// The notice names the site only: the page can change the window behind the same words.
#[test]
fn another_window_of_the_same_site_waits_again() {
    let mut screen = screen();
    appears(&mut screen, blocked(WINDOW), 10_000);
    let place = screen.middle(Id::OpenBlocked);
    moves(&mut screen, (place.0 - 40, place.1), 10_000);
    moves(&mut screen, place, 10_100);
    appears(&mut screen, blocked("https://pub.test/other"), 11_000);
    assert!(click(&mut screen, place, 11_100).is_empty());
}

/// What refuses is never late.
#[test]
fn a_button_that_gives_nothing_answers_at_once() {
    let mut screen = screen();
    appears(&mut screen, blocked(WINDOW), 10_000);
    let place = screen.middle(Id::CloseBlocked);
    let closed = json!({ "cmd": "open-blocked-window", "open": false, "address": WINDOW });
    assert_eq!(click(&mut screen, place, 10_010), [closed]);
}

/// Windows gives the clicks before it asks for the drawing.
#[test]
fn a_button_that_nobody_saw_gives_nothing() {
    let mut screen = screen();
    let place = {
        appears(&mut screen, blocked(WINDOW), 10_000);
        let place = screen.middle(Id::OpenBlocked);
        appears(&mut screen, blocked(""), 11_000);
        place
    };
    screen.interface.set_time(12_000);
    let page = json!({
        "tab": 2, "kind": "page", "url": "https://sea.test/", "painted": true, "blockedWindow": WINDOW,
    });
    screen.change_unseen("page", page);
    let far = (place.0 + 8, place.1);
    moves(&mut screen, place, 12_100);
    moves(&mut screen, far, 12_200);
    assert!(click(&mut screen, place, 30_000).is_empty());
    screen.interface.set_time(31_000);
    screen.interface.drawn(false);
    moves(&mut screen, place, 32_000);
    moves(&mut screen, far, 32_100);
    assert_eq!(click(&mut screen, place, 32_500), [opened()]);
}

/// The program did something else for a while: what the user did then was not for this button.
#[test]
fn the_time_that_counts_is_the_one_of_the_hand() {
    let late = |lateness: u32| {
        let mut screen = screen();
        appears(&mut screen, blocked(WINDOW), 10_000);
        let (x, y) = screen.middle(Id::OpenBlocked);
        moves(&mut screen, (x, y), 10_100);
        moves(&mut screen, (x + 8, y), 10_200);
        screen.interface.set_time(11_000);
        screen.interface.set_gesture(lateness, false);
        screen.interface.mouse_pressed(x, y);
        screen.interface.mouse_released(x, y);
        screen.interface.take_requests().contains(&opened())
    };
    assert!(late(500));
    assert!(!late(501));
    assert!(!late(5_000), "before the button");

    // A movement from before says nothing of the hand since.
    let mut screen = screen();
    appears(&mut screen, blocked(WINDOW), 10_000);
    let (x, y) = screen.middle(Id::OpenBlocked);
    for step in [0, 8, 16] {
        screen.interface.set_time(10_600);
        screen.interface.set_gesture(700, false);
        screen.interface.mouse_moved(x + step, y);
    }
    assert!(click(&mut screen, (x, y), 12_000).is_empty());
}

/// Somebody who clicks without a pause never gives anything.
#[test]
fn a_hand_that_clicks_all_the_time_gives_nothing() {
    let mut screen = screen();
    appears(&mut screen, blocked(WINDOW), 10_000);
    let (x, y) = screen.middle(Id::OpenBlocked);
    for turn in 0..14 {
        let time = 10_300 + turn * 700;
        moves(&mut screen, (x, y), time - 20);
        moves(&mut screen, (x + 9, y), time - 10);
        assert!(click(&mut screen, (x, y), time).is_empty(), "at {time}");
    }
}

/// Windows shows a finger as a mouse that jumps to its place, and does not move there.
#[test]
fn a_finger_only_waits() {
    let mut screen = screen();
    appears(&mut screen, blocked(WINDOW), 10_000);
    let (x, y) = screen.middle(Id::OpenBlocked);
    let mut tap = |time| {
        screen.interface.set_time(time);
        screen.interface.set_gesture(0, true);
        screen.interface.mouse_moved(x, y);
        screen.interface.mouse_pressed(x, y);
        screen.interface.mouse_released(x, y);
        screen.interface.take_requests().contains(&opened())
    };
    assert!(!tap(11_499));
    assert!(!tap(12_998));
    assert!(tap(14_498));
    assert!(!tap(14_600), "a double tap is one answer");
}

/// The browser has not hidden it yet.
#[test]
fn a_press_is_one_answer() {
    let mut screen = screen();
    appears(&mut screen, blocked(WINDOW), 10_000);
    let (x, y) = screen.middle(Id::OpenBlocked);
    moves(&mut screen, (x, y), 10_100);
    moves(&mut screen, (x + 8, y), 10_200);
    assert_eq!(click(&mut screen, (x, y), 10_600), [opened()]);
    assert!(click(&mut screen, (x, y), 10_700).is_empty());
}
