//! The groups that open next to the menu of a tab, with the keyboard and with the mouse.

mod common;

use brume_native::{Id, MenuKey, Theme};
use common::Screen;
use serde_json::{Value, json};

const MOVE: &str = "Déplacer vers";

fn screen(width: f64) -> Screen {
    let state = serde_json::from_str(include_str!("states/simple.json")).unwrap();
    let mut screen = Screen::new((width, 760.0), 1.0, Theme::Light, state);
    let (x, y) = screen.middle(Id::Tab(6));
    screen.interface.right_clicked(x, y);
    screen.interface.arrange();
    screen
}

fn is_open(screen: &Screen) -> bool {
    screen.interface.part(Id::BranchFrame).is_some()
}

fn current(screen: &Screen) -> Vec<Id> {
    let current = screen.interface.parts();
    let current = current
        .filter(|part| part.is_selected && matches!(part.id, Id::MenuLine(_) | Id::BranchLine(_)));
    current.map(|part| part.id).collect()
}

fn press(screen: &mut Screen, key: MenuKey) {
    screen.interface.menu_key(key);
    screen.interface.arrange();
}

fn moved(group: Value) -> [Value; 2] {
    let command = json!({ "cmd": "group", "action": "move", "tab": 6, "group": group });
    [json!({ "cmd": "focus-page" }), command]
}

#[test]
fn the_keyboard_goes_among_the_groups_and_comes_back() {
    let mut screen = screen(1200.0);
    let line = screen.line(MOVE);
    press(&mut screen, MenuKey::Letter('d'));
    while current(&screen) != [line] {
        press(&mut screen, MenuKey::Down);
    }
    assert!(!is_open(&screen));
    press(&mut screen, MenuKey::Left);
    assert_eq!(current(&screen), [line]);

    // Only one line is the one that Enter runs.
    press(&mut screen, MenuKey::Right);
    assert_eq!(current(&screen), [Id::BranchLine(0)]);
    press(&mut screen, MenuKey::Left);
    assert!(!is_open(&screen));
    assert_eq!(current(&screen), [line]);

    press(&mut screen, MenuKey::Enter);
    assert_eq!(current(&screen), [Id::BranchLine(0)]);
    press(&mut screen, MenuKey::Enter);
    assert!(!screen.interface.has_menu());
    assert_eq!(screen.interface.take_requests(), moved(json!(1)));
}

#[test]
fn the_mouse_has_time_to_reach_the_groups() {
    let mut screen = screen(1200.0);
    screen.interface.set_time(1000);
    screen.move_to(screen.line(MOVE));
    assert!(is_open(&screen));
    let (menu, groups) = (screen.area(Id::MenuFrame), screen.area(Id::BranchFrame));
    assert!(groups.left > menu.right && groups.left < menu.right + 12);

    // The way to a group goes over the next line.
    screen.move_to(Id::MenuLine(3));
    screen.interface.set_time(1299);
    screen.interface.arrange();
    assert!(is_open(&screen));
    screen.move_to(Id::BranchLine(0));
    screen.interface.set_time(5000);
    screen.interface.arrange();
    assert_eq!(current(&screen), [Id::BranchLine(0)]);

    // It goes away without another gesture.
    screen.move_to(Id::MenuLine(3));
    assert!(screen.interface.next_move().is_some_and(|wait| wait <= 300));
    screen.interface.set_time(5300);
    screen.interface.arrange();
    assert!(!is_open(&screen));
    assert_eq!(current(&screen), [Id::MenuLine(3)]);

    screen.move_to(screen.line(MOVE));
    assert_eq!(screen.click(Id::BranchLine(0)), moved(json!(1)));
}

#[test]
fn the_groups_stay_in_a_small_window() {
    for width in [420.0, 700.0, 1200.0] {
        let mut screen = screen(width);
        screen.click(screen.line(MOVE));
        let groups = screen.area(Id::BranchFrame);
        assert!(
            groups.left >= 8 && groups.right <= width as i32 - 8,
            "{width}: {groups:?}"
        );
        assert!(
            groups.top >= 8 && groups.bottom <= 752,
            "{width}: {groups:?}"
        );
        // Its line stays in sight.
        let line = screen.area(screen.line(MOVE));
        assert!(
            groups.top >= line.bottom || groups.left >= line.right || groups.right <= line.left,
            "{width}: {groups:?} {line:?}"
        );
    }
}
