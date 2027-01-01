//! The command palette: where it is, its keyboard, and what its lines ask.

mod common;

use brume_native::{FieldKey, Id, Rect, Theme};
use common::Screen;
use serde_json::{Value, json};

const FRAME: Id = Id::PaletteFrame;
const ENTER: FieldKey = FieldKey::Enter {
    control: false,
    alt: false,
    shift: false,
};

fn open(size: (f64, f64), scale: f64, text: &str) -> Screen {
    let tabs: Vec<Value> = (1..=9)
        .map(|id| json!({ "id": id, "kind": "page", "title": format!("Sea {id}"), "url": "https://sea.test/" }))
        .collect();
    let state = json!({
        "page": { "kind": "page", "url": "https://sea.test/", "painted": true },
        "tabs": { "active": 1, "canReopen": true, "list": tabs },
        "bookmarks": [{ "id": 7, "title": "Port", "url": "https://port.test/", "folder": "" }],
        "settings": { "language": "english", "system": "windows", "blocker": true },
        "window": { "focused": true },
    });
    let mut screen = Screen::new(size, scale, Theme::Light, state);
    screen.interface.toggle_palette();
    write(&mut screen, text);
    screen.interface.take_requests();
    screen
}

fn write(screen: &mut Screen, text: &str) {
    screen.interface.typed(text);
    screen.interface.arrange();
}

fn press(screen: &mut Screen, key: FieldKey) -> Vec<Value> {
    assert!(screen.interface.field_key(key, ""), "{key:?}");
    screen.interface.arrange();
    screen.interface.take_requests()
}

fn is_open(screen: &Screen) -> bool {
    screen.interface.part(FRAME).is_some()
}

fn lines(screen: &Screen) -> Vec<(usize, String, Rect, bool)> {
    let parts = screen.interface.parts();
    let lines = parts.filter_map(|part| match part.id {
        Id::Result(index) => Some((index, part.name.clone(), part.area, part.is_selected)),
        _ => None,
    });
    lines.collect()
}

fn focus() -> Value {
    json!({ "cmd": "focus-page" })
}

#[test]
fn it_is_whole_in_every_window() {
    for size in [(1280.0, 800.0), (1920.0, 1080.0), (480.0, 360.0)] {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for text in ["", "sea", "nothing like this"] {
                let screen = open(size, scale, text);
                let (frame, field) = (screen.area(FRAME), screen.interface.field().unwrap());
                let whole = screen.interface.panel_area().unwrap();
                let window = Rect::new(0, 0, screen.size.0, screen.size.1);
                assert_eq!(whole.common(window), whole, "{size:?} {scale} {text:?}");
                assert_eq!(field.area.common(frame), field.area);
                assert!(field.is_above_page && field.area.height() > 0);
                assert!(!lines(&screen).is_empty());
                for (_, name, area, _) in lines(&screen) {
                    assert_eq!(area.common(frame), area, "{name}");
                    assert!(area.is_empty() || area.top >= field.area.bottom);
                }
            }
        }
    }
}

#[test]
fn the_keyboard_goes_through_every_line_and_back_to_the_first() {
    let mut screen = open((1280.0, 500.0), 1.0, "");
    let count = lines(&screen).len();
    // Five tabs, and all the actions of Windows on a page.
    assert_eq!(count, 5 + 17);
    for step in 0..=count {
        let lines = lines(&screen);
        let chosen: Vec<_> = lines.iter().filter(|line| line.3).collect();
        assert_eq!(chosen.len(), 1);
        assert_eq!(chosen[0].0, step % count);
        assert_eq!(chosen[0].2.height(), 36, "whole in sight: {step}");
        press(&mut screen, FieldKey::Down);
    }
    press(&mut screen, FieldKey::Up);
    press(&mut screen, FieldKey::Up);
    assert!(lines(&screen)[count - 1].3);
    // Another text starts from its first line.
    write(&mut screen, "sea");
    assert!(lines(&screen)[0].3);
}

#[test]
fn the_wheel_shows_the_end_of_the_list() {
    let mut screen = open((1280.0, 500.0), 1.0, "");
    let count = lines(&screen).len();
    assert!(
        screen
            .interface
            .part(Id::Result(count - 1))
            .unwrap()
            .area
            .is_empty()
    );
    screen.move_to(Id::Result(1));
    screen.interface.wheel_turned(50.0);
    screen.interface.arrange();
    assert_eq!(screen.area(Id::Result(count - 1)).height(), 36);
    assert!(is_open(&screen));
}

#[test]
fn enter_runs_what_is_chosen() {
    let run = |action: &str| json!({ "cmd": "run", "action": action });
    let mut screen = open((1280.0, 800.0), 1.0, "print");
    assert_eq!(press(&mut screen, ENTER), [focus(), run("print")]);
    assert!(!is_open(&screen) && screen.interface.field().is_none());

    let mut screen = open((1280.0, 800.0), 1.0, "sea 4");
    let tab = json!({ "cmd": "select-tab", "id": 4 });
    assert_eq!(press(&mut screen, ENTER), [focus(), tab]);

    let mut screen = open((1280.0, 800.0), 1.0, "port");
    let behind = FieldKey::Enter {
        control: true,
        alt: false,
        shift: false,
    };
    let page = json!({
        "cmd": "navigate", "input": "https://port.test/", "newTab": true, "background": true,
    });
    assert_eq!(press(&mut screen, behind), [focus(), page]);
}

#[test]
fn the_mouse_runs_a_line_and_closes_it_elsewhere() {
    let mut screen = open((1280.0, 800.0), 1.0, "full");
    let asked = screen.click(Id::Result(0));
    assert_eq!(
        asked,
        [focus(), json!({ "cmd": "run", "action": "fullscreen" })]
    );
    assert!(!is_open(&screen));

    let mut screen = open((1280.0, 800.0), 1.0, "");
    // Beside the field, where nothing happens.
    let (left, top) = (screen.area(FRAME).left + 12, screen.area(FRAME).top + 12);
    screen.interface.mouse_pressed(left, top);
    screen.interface.mouse_released(left, top);
    screen.interface.arrange();
    assert!(screen.interface.take_requests().is_empty());
    assert!(is_open(&screen));
    screen.interface.mouse_pressed(4, 700);
    screen.interface.mouse_released(4, 700);
    screen.interface.arrange();
    assert!(!is_open(&screen));
    assert_eq!(screen.interface.take_requests(), [focus()]);
}

#[test]
fn a_screen_reader_runs_a_line_that_is_out_of_sight() {
    let mut screen = open((1280.0, 500.0), 1.0, "");
    let last = lines(&screen).len() - 1;
    assert!(
        screen
            .interface
            .use_part(|part| part.id == Id::Result(last))
    );
    let mullvad = json!({ "cmd": "open", "panel": "mullvad" });
    assert_eq!(screen.interface.take_requests(), [focus(), mullvad]);
}

#[test]
fn escape_closes_it_and_a_lost_field_too() {
    let mut screen = open((1280.0, 800.0), 1.0, "sea");
    assert!(press(&mut screen, FieldKey::Next).is_empty());
    assert_eq!(press(&mut screen, FieldKey::Escape), [focus()]);
    assert!(!is_open(&screen));
    // Nothing is left of it the next time.
    screen.interface.toggle_palette();
    screen.interface.arrange();
    assert_eq!(screen.interface.field().unwrap().text, "");
    // The page took the keyboard: it must not lose it again.
    screen.interface.take_requests();
    screen.interface.stop_typing();
    screen.interface.arrange();
    assert!(!is_open(&screen) && screen.interface.take_requests().is_empty());
}

/// Enter must never run something else than the line that is shown.
#[test]
fn a_tab_that_goes_away_leaves_a_line_to_run() {
    let mut screen = open((1280.0, 800.0), 1.0, "sea 9");
    press(&mut screen, FieldKey::Down);
    assert!(lines(&screen).last().unwrap().3);
    let tabs = json!({ "active": 1, "list": [{ "id": 1, "kind": "page", "title": "Sea 1", "url": "https://sea.test/" }] });
    screen.change("tabs", tabs);
    let shown = lines(&screen);
    assert_eq!(shown.len(), 1);
    assert!(shown[0].3);
    let search =
        json!({ "cmd": "navigate", "input": "sea 9", "newTab": false, "background": false });
    assert_eq!(press(&mut screen, ENTER), [focus(), search]);
}
