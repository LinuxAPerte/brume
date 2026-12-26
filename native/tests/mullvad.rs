//! The panel of the Mullvad mode: what it asks of the proxy before the mode is on, and where it is.

mod common;

use brume_native::{Id, MenuKey, Step, Theme};
use common::Screen;
use serde_json::{Value, json};

const FRAME: Id = Id::MullvadFrame;
const SWITCH: Id = Id::MullvadStep(Step::Switch);

fn settings(is_on: bool) -> Value {
    json!({
        "language": "french", "system": "windows", "blocker": true, "mullvad": is_on,
        "proxyHost": "10.64.0.1", "proxyPort": 1080,
    })
}

fn screen(size: (f64, f64), scale: f64, is_on: bool, proxy: &str) -> Screen {
    let state = json!({
        "page": { "kind": "page", "url": "https://sea.test/", "origin": "https://sea.test", "site": "sea.test" },
        "window": { "focused": true }, "settings": settings(is_on), "proxy": proxy,
    });
    Screen::new(size, scale, Theme::Light, state)
}

fn open(size: (f64, f64), is_on: bool, proxy: &str) -> Screen {
    let mut screen = screen(size, 1.0, is_on, proxy);
    screen.interface.toggle_mullvad();
    screen.interface.arrange();
    screen
}

fn has(screen: &Screen, id: Id) -> bool {
    screen.interface.part(id).is_some()
}

fn answer(screen: &mut Screen, reachable: bool) -> Vec<Value> {
    let message = json!({ "type": "probe", "reachable": reachable });
    screen.interface.answered(&message);
    screen.interface.arrange();
    screen.interface.take_requests()
}

fn turn(is_on: bool) -> Value {
    json!({ "cmd": "set", "change": { "mullvad": is_on } })
}

fn probe() -> Value {
    json!({ "cmd": "probe-proxy" })
}

#[test]
fn its_button_asks_for_it_and_it_ends_where_the_button_ends() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for (is_on, proxy) in [(false, "off"), (true, "unreachable")] {
            let mut screen = screen((1280.0, 800.0), scale, is_on, proxy);
            let asked = screen.click(Id::Mullvad);
            assert_eq!(asked, [json!({ "cmd": "open", "panel": "mullvad" })]);
            screen.interface.toggle_mullvad();
            screen.interface.arrange();
            let (panel, button) = (screen.area(FRAME), screen.area(Id::Mullvad));
            let far = (panel.right - button.right).abs();
            assert!(f64::from(far) <= 2.0 * scale, "{panel:?} {button:?}");
            assert!(panel.top >= button.bottom);
        }
    }
}

#[test]
fn the_mode_is_only_turned_on_when_the_proxy_answers() {
    let mut screen = open((1280.0, 800.0), false, "off");
    let is_on = |screen: &Screen| screen.interface.part(SWITCH).unwrap().is_selected;
    assert_eq!(screen.click(SWITCH), [probe()]);
    assert!(is_on(&screen) && has(&screen, FRAME));
    assert_eq!(answer(&mut screen, true), [turn(true)]);
    // Only the first answer counts.
    assert!(answer(&mut screen, true).is_empty());

    let mut screen = open((1280.0, 800.0), false, "off");
    screen.click(SWITCH);
    assert!(answer(&mut screen, false).is_empty());
    assert!(!is_on(&screen));
    let said = &screen.interface.part(Id::MullvadText).unwrap().name;
    assert!(said.contains("10.64.0.1:1080"), "{said}");
    assert_eq!(screen.click(Id::MullvadStep(Step::Probe)), [probe()]);
    assert!(!has(&screen, Id::MullvadText));
    answer(&mut screen, false);
    assert_eq!(screen.click(Id::MullvadStep(Step::Anyway)), [turn(true)]);
}

#[test]
fn a_user_who_changes_their_mind_is_followed() {
    let mut screen = open((1280.0, 800.0), false, "off");
    screen.click(SWITCH);
    assert_eq!(screen.click(SWITCH), [turn(false)]);
    assert!(answer(&mut screen, true).is_empty());
    // An answer still counts when the panel was closed meanwhile.
    screen.click(SWITCH);
    screen.interface.key(MenuKey::Close);
    screen.interface.arrange();
    screen.interface.take_requests();
    assert!(!has(&screen, FRAME));
    assert_eq!(answer(&mut screen, true), [turn(true)]);
}

#[test]
fn a_proxy_that_is_gone_can_be_asked_again() {
    let mut screen = open((1280.0, 800.0), true, "unreachable");
    let check = Id::MullvadStep(Step::Check);
    assert_eq!(screen.click(check), [json!({ "cmd": "check-proxy" })]);
    screen.change("proxy", json!("connected"));
    assert!(!has(&screen, check) && has(&screen, Id::MullvadText));
    assert_eq!(screen.click(SWITCH), [turn(false)]);
}

#[test]
fn the_keyboard_goes_through_it_in_a_small_window_too() {
    // The smallest window that Brume can have.
    for size in [(480.0, 360.0), (1280.0, 800.0)] {
        let mut screen = open(size, false, "off");
        screen.interface.key(MenuKey::Enter);
        assert!(screen.interface.take_requests().is_empty(), "nothing yet");
        screen.interface.key(MenuKey::Next);
        screen.interface.key(MenuKey::Enter);
        assert_eq!(screen.interface.take_requests(), [probe()]);
        answer(&mut screen, false);
        let frame = screen.area(FRAME);
        assert!(f64::from(frame.bottom) <= size.1, "{frame:?}");
        for step in [Step::Anyway, Step::Probe, Step::Switch, Step::Anyway] {
            screen.interface.key(MenuKey::Next);
            screen.interface.arrange();
            let id = Id::MullvadStep(step);
            let part = screen.interface.part(id).unwrap();
            assert!(part.has_keyboard, "{id}");
            let area = screen.area(id);
            if step != Step::Switch {
                assert!(
                    area.top > frame.top && area.bottom < frame.bottom,
                    "{id} {area:?}"
                );
            }
        }
        screen.interface.key(MenuKey::Enter);
        assert_eq!(screen.interface.take_requests(), [turn(true)]);
        screen.interface.key(MenuKey::Close);
        screen.interface.arrange();
        assert!(!has(&screen, FRAME));
        assert_eq!(
            screen.interface.take_requests(),
            [json!({ "cmd": "focus-page" })]
        );
    }
}

#[test]
fn it_is_in_the_middle_without_its_button() {
    let mut screen = open((1280.0, 800.0), false, "off");
    screen.change("window", json!({ "focused": true, "fullscreen": true }));
    let area = screen.area(FRAME);
    assert!(((area.left + area.right) / 2 - 640).abs() <= 2, "{area:?}");
}
