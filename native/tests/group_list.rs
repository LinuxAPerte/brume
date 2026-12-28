//! The list of a folded group, under the mouse.

mod common;

use brume_native::{Column, Id, InList, Theme};
use common::{Screen, merge};
use serde_json::{Value, json};

const CSS: &str = include_str!("../../ui/css/shared/panels.css");
const HEAD: Id = Id::Column(Column::Group(2));
const FRAME: Id = Id::InList(InList::Frame);

fn screen(settings: Value) -> Screen {
    let mut state: Value = serde_json::from_str(include_str!("states/simple.json")).unwrap();
    merge(&mut state, json!({ "settings": settings }));
    Screen::new((1200.0, 760.0), 1.0, Theme::Light, state)
}

fn narrow() -> Screen {
    screen(json!({ "sidebarCollapsed": true }))
}

fn wait(screen: &mut Screen, time: u64) -> bool {
    screen.interface.set_time(time);
    screen.interface.arrange();
    screen.interface.part(FRAME).is_some()
}

/// The mouse goes there at this time.
fn go(screen: &mut Screen, id: Id, time: u64) {
    screen.interface.set_time(time);
    screen.move_to(id);
}

#[test]
fn it_comes_next_to_the_group_then_leaves_after_the_mouse() {
    let mut screen = narrow();
    go(&mut screen, HEAD, 1000);
    assert!(!wait(&mut screen, 1159));
    // It comes, and leaves, without another gesture.
    assert_eq!(screen.interface.next_move(), Some(1));
    assert!(wait(&mut screen, 1160));
    let (head, frame) = (screen.area(HEAD), screen.area(FRAME));
    assert!(CSS.contains("width: min(640px, 100% - 16px)"));
    assert_eq!(
        (frame.left, frame.top, frame.width()),
        (head.right + 8, head.top, 640)
    );
    // The page keeps the keyboard, and the mouse can use the list.
    assert!(screen.interface.is_panel_used() && !screen.interface.has_keyboard());

    // Between the two, the mouse is on nothing for a while.
    screen.interface.mouse_left();
    assert!(wait(&mut screen, 2000));
    go(&mut screen, Id::Tab(4), 2100);
    assert!(wait(&mut screen, 9000));
    screen.interface.mouse_left();
    assert!(wait(&mut screen, 9001));
    assert!(screen.interface.next_move().is_some_and(|wait| wait <= 160));
    assert!(wait(&mut screen, 9160));
    assert!(!wait(&mut screen, 9161));
}

#[test]
fn its_tabs_and_its_buttons_do_what_they_say() {
    let open = || {
        let mut screen = narrow();
        go(&mut screen, HEAD, 1000);
        assert!(wait(&mut screen, 1160));
        screen.interface.take_requests();
        screen
    };
    let mut screen = open();
    assert_eq!(
        screen.click(Id::Tab(5)),
        [json!({ "cmd": "select-tab", "id": 5 })]
    );
    // It holds no other place for it: the mouse that goes on moves nothing.
    let frame = screen.area(FRAME);
    let (x, y) = screen.middle(Id::Tab(5));
    screen.interface.mouse_pressed(x, y);
    screen.interface.mouse_moved(x, frame.bottom - 2);
    let requests = screen.interface.take_requests();
    assert!(
        requests.iter().all(|request| request["cmd"] != "move-tab"),
        "{requests:?}"
    );

    let mut screen = open();
    go(&mut screen, Id::Tab(4), 1200);
    assert_eq!(
        screen.click(Id::CloseTab(4)),
        [json!({ "cmd": "close-tab", "id": 4 })]
    );

    let mut screen = open();
    let add = json!({ "cmd": "group", "action": "add", "id": 2 });
    assert_eq!(screen.click(Id::InList(InList::Add)), [add]);
    screen.interface.arrange();
    assert!(screen.interface.part(FRAME).is_none());

    let mut screen = open();
    let head = screen.area(HEAD);
    let data = json!({ "group": 2, "x": f64::from(head.right), "y": f64::from(head.top) });
    let edit = json!({ "cmd": "open", "panel": "group-edit", "data": data });
    assert_eq!(screen.click(Id::InList(InList::Edit)), [edit]);

    // The menu of a tab takes its place.
    let mut screen = open();
    let (x, y) = screen.middle(Id::Tab(4));
    screen.interface.right_clicked(x, y);
    screen.interface.arrange();
    assert!(screen.interface.part(Id::MenuFrame).is_some());
    assert!(screen.interface.part(FRAME).is_none());
}

#[test]
fn only_a_group_whose_tabs_are_out_of_sight_has_one() {
    let mut screen = self::screen(json!({}));
    go(&mut screen, HEAD, 1000);
    assert!(!wait(&mut screen, 5000), "its tabs open under it");
    let mut screen = self::screen(json!({ "tabLayout": "horizontal" }));
    go(&mut screen, HEAD, 1000);
    assert!(wait(&mut screen, 5000));
    let (head, frame) = (screen.area(HEAD), screen.area(FRAME));
    assert_eq!((frame.left, frame.top), (head.left + 8, head.bottom));
    go(&mut screen, Id::Column(Column::Group(1)), 6000);
    assert!(!wait(&mut screen, 7000), "it is not folded");
}

#[test]
fn a_long_list_stays_in_the_window_and_the_wheel_goes_through_it() {
    let mut screen = narrow();
    let list: Vec<Value> = (4..34)
        .map(|id| json!({ "id": id, "kind": "page", "title": format!("Page {id}"), "group": 2 }))
        .collect();
    let groups = json!([{ "id": 2, "name": "Recipes", "colour": 2, "isFolded": true }]);
    screen.change(
        "tabs",
        json!({ "list": list, "groups": groups, "active": 4 }),
    );
    go(&mut screen, HEAD, 1000);
    assert!(wait(&mut screen, 1160));
    let frame = screen.area(FRAME);
    assert!(frame.bottom <= 760, "{frame:?}");
    assert!(screen.area(Id::Tab(33)).is_empty());
    go(&mut screen, Id::Tab(5), 1200);
    screen.interface.wheel_turned(1000.0);
    assert!(wait(&mut screen, 1300));
    let last = screen.area(Id::Tab(33));
    assert!(!last.is_empty() && last.bottom <= frame.bottom);
}
