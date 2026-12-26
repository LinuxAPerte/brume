//! The mouse on the bars: what it changes on the screen, and what Brume is asked to do.

mod common;

use brume_native::{FieldKey, Id, Interface, Rect, Role, Theme};
use common::Screen;
use serde_json::{Value, json};

fn screen(changes: Value) -> Screen {
    Screen::new((1280.0, 300.0), 1.0, Theme::Light, changes)
}

#[test]
fn buttons_send_the_commands_of_the_web_interface() {
    let mut screen = screen(json!({}));
    let run = |action: &str| vec![json!({ "cmd": "run", "action": action })];
    assert_eq!(screen.click(Id::NewTab), run("new-tab"));
    assert_eq!(screen.click(Id::Back), run("back"));
    assert_eq!(screen.click(Id::Reload), run("reload"));
    assert_eq!(screen.click(Id::Zoom), run("zoom-reset"));
    let close = json!({ "cmd": "window", "action": "close" });
    assert_eq!(screen.click(Id::Close), [close]);
    let mute = json!({ "cmd": "mute-tab", "id": 3, "muted": true });
    assert_eq!(screen.click(Id::MuteTab(3)), [mute]);
    let close = json!({ "cmd": "close-tab", "id": 2 });
    assert_eq!(screen.click(Id::CloseTab(2)), [close]);
    // There is no page after this one.
    assert_eq!(screen.click(Id::Forward), Vec::<Value>::new());
}

#[test]
fn a_tab_is_chosen_as_soon_as_it_is_pressed() {
    let mut screen = screen(json!({}));
    let (x, y) = screen.middle(Id::Tab(5));
    screen.interface.mouse_pressed(x, y);
    let select = json!({ "cmd": "select-tab", "id": 5 });
    assert_eq!(screen.interface.take_requests(), [select]);
}

#[test]
fn a_button_left_before_the_end_does_nothing() {
    let mut screen = screen(json!({}));
    let (x, y) = screen.middle(Id::Close);
    screen.interface.mouse_pressed(x, y);
    screen.interface.mouse_released(x - 60, y);
    assert!(screen.interface.take_requests().is_empty());
}

#[test]
fn the_empty_places_move_the_window() {
    let mut screen = screen(json!({}));
    let right = screen.area(Id::NewTab).right;
    screen.interface.mouse_pressed(right + 10, 20);
    let drag = json!({ "cmd": "drag", "area": "move" });
    assert_eq!(screen.interface.take_requests(), [drag]);
}

#[test]
fn only_the_tab_under_the_mouse_is_drawn_again() {
    let mut screen = screen(json!({}));
    let tab = screen.area(Id::Tab(6));
    screen.move_to(Id::Tab(6));
    let changes = screen.interface.take_changes();
    assert!(!changes.is_empty());
    for area in &changes {
        assert_eq!(area.common(tab), *area, "{area:?} goes out of {tab:?}");
    }
    screen.interface.arrange();
    assert!(screen.interface.take_changes().is_empty(), "nothing moved");
}

/// Drawing a part must give the same pixels as drawing all of it.
#[test]
fn a_part_drawn_again_is_the_same_as_the_whole() {
    let mut screen = screen(json!({}));
    for id in [Id::Tab(6), Id::CloseTab(2), Id::Site, Id::Close, Id::Menu] {
        screen.move_to(id);
        assert!(screen.draw_changes() > 0, "{id:?}");
    }
    let mut whole = Screen::new((1280.0, 300.0), 1.0, Theme::Light, json!({}));
    whole.move_to(Id::Menu);
    whole.draw_changes();
    assert!(screen.pixels == whole.pixels);
}

#[test]
fn everything_that_can_be_used_has_a_name() {
    for layout in ["horizontal", "vertical"] {
        let screen = screen(json!({ "settings": { "tabLayout": layout } }));
        for part in screen.interface.parts() {
            assert_eq!(part.name.is_empty(), part.role == Role::None, "{part:?}");
        }
    }
}

#[test]
fn a_tab_that_is_pulled_takes_the_place_of_the_others() {
    let mut screen = screen(json!({}));
    let ((x, y), (after, _)) = (screen.middle(Id::Tab(2)), screen.middle(Id::Tab(3)));
    let select = json!({ "cmd": "select-tab", "id": 2 });
    screen.interface.mouse_pressed(x, y);
    screen.interface.mouse_moved(x + 3, y);
    assert_eq!(
        screen.interface.take_requests(),
        [select],
        "a press that trembles"
    );
    screen.interface.mouse_moved(after + 1, y);
    let place = |index: usize| json!({ "cmd": "move-tab", "id": 2, "index": index });
    let first = screen.interface.take_requests();
    assert_eq!(first.len(), 1);
    screen.interface.mouse_moved(after + 2, y);
    assert!(screen.interface.take_requests().is_empty(), "asked once");
    screen.interface.mouse_moved(0, y);
    assert_eq!(screen.interface.take_requests(), [place(0)]);
    screen.interface.mouse_released(0, y);
    screen.interface.mouse_moved(after, y);
    assert!(
        screen.interface.take_requests().is_empty(),
        "no longer held"
    );
}

#[test]
fn the_other_buttons_act_on_the_tabs() {
    let mut screen = screen(json!({}));
    let (x, y) = screen.middle(Id::Tab(3));
    screen.interface.middle_clicked(x, y);
    let close = json!({ "cmd": "close-tab", "id": 3 });
    assert_eq!(screen.interface.take_requests(), [close]);
    screen.interface.right_clicked(x, y);
    screen.interface.arrange();
    let mute = json!({ "cmd": "mute-tab", "id": 3, "muted": true });
    let line = screen.line("Couper le son");
    assert_eq!(screen.click(line), [json!({ "cmd": "focus-page" }), mute]);
    let (x, y) = screen.middle(Id::Menu);
    screen.interface.middle_clicked(x, y);
    screen.interface.right_clicked(x, y);
    assert!(screen.interface.take_requests().is_empty());
}

#[test]
fn the_wheel_moves_the_tabs_that_do_not_fit() {
    let tabs: Vec<_> = (1..=30)
        .map(|id| json!({ "id": id, "kind": "page", "title": format!("Page {id}"), "url": "https://a.test/" }))
        .collect();
    for layout in ["horizontal", "vertical"] {
        let mut screen = screen(json!({
            "settings": { "tabLayout": layout },
            "tabs": { "list": tabs, "active": 1 },
        }));
        // The ones at the edges are cut.
        let places = |screen: &Screen| {
            let whole = |id: &u32| {
                let area = screen.interface.part(Id::Tab(*id)).map(|part| part.area);
                area.filter(|area| !area.is_empty()).map(|area| (*id, area))
            };
            (1..=30)
                .collect::<Vec<u32>>()
                .iter()
                .filter_map(whole)
                .collect::<Vec<_>>()
        };
        let start = places(&screen);
        screen.move_to(Id::Tab(1));
        screen.interface.wheel_turned(-1.0);
        screen.interface.arrange();
        assert_eq!(
            places(&screen),
            start,
            "{layout}: nothing is before the first tab"
        );
        screen.interface.wheel_turned(1.0);
        screen.interface.arrange();
        let moved = places(&screen);
        let steps: Vec<_> = start
            .iter()
            .filter_map(|(id, old)| {
                let (_, new) = moved.iter().find(|(other, _)| other == id)?;
                let size = |area: &Rect| (area.width(), area.height());
                (size(old) == size(new)).then_some((old.left - new.left) + (old.top - new.top))
            })
            .collect();
        assert!(
            !steps.is_empty() && steps.iter().all(|&step| step == 100),
            "{layout}: {steps:?}"
        );
        // The active tab comes in sight, whatever the wheel did.
        screen.change("tabs", json!({ "list": tabs, "active": 30 }));
        let last = screen.area(Id::Tab(30));
        assert!(
            last.right <= 1280 && last.bottom <= 300,
            "{layout}: {last:?}"
        );
        screen.interface.wheel_turned(-100.0);
        screen.interface.arrange();
        // It is narrower than when it was in use.
        let corner = |places: &[(u32, Rect)]| (places[0].0, places[0].1.left, places[0].1.top);
        assert_eq!(
            corner(&places(&screen)),
            corner(&start),
            "{layout}: the user can go elsewhere"
        );
    }
}

#[test]
fn a_sleeping_tab_wakes_up_under_the_mouse() {
    let mut screen = screen(json!({ "window": { "focused": false } }));
    let list = json!([
        { "id": 1, "kind": "page", "title": "One", "url": "https://a.test/", "sleep": "awake" },
        { "id": 2, "kind": "page", "title": "Two", "url": "https://b.test/", "sleep": "closed" },
    ]);
    screen.change("tabs", json!({ "list": list, "active": 1 }));
    screen.interface.set_time(1000);
    screen.move_to(Id::Tab(1));
    assert!(screen.interface.next_move().is_none());
    screen.move_to(Id::Tab(2));
    assert_eq!(screen.interface.next_move(), Some(80));
    screen.interface.set_time(1079);
    screen.interface.arrange();
    assert!(screen.interface.take_requests().is_empty());
    screen.interface.set_time(1080);
    screen.interface.arrange();
    let approach = json!({ "cmd": "approach-tab", "id": 2 });
    assert_eq!(screen.interface.take_requests(), [approach]);
    screen.interface.arrange();
    assert!(screen.interface.take_requests().is_empty(), "asked once");
    assert!(screen.interface.next_move().is_none());
}

#[test]
fn an_address_is_typed_and_a_line_of_the_list_is_chosen() {
    let mut screen = screen(json!({ "bookmarks": [
        { "id": 1, "title": "Estuaire", "url": "https://sea.test/", "folder": "" },
    ] }));
    assert_eq!(screen.interface.field(), None);
    assert_eq!(
        screen.click(Id::Address),
        [json!({ "cmd": "run", "action": "focus-address" })]
    );
    screen.interface.start_typing();
    screen.interface.arrange();
    let field = screen.interface.field().unwrap();
    assert!(field.text.starts_with("https://"), "{}", field.text);
    assert_eq!(field.area.common(screen.area(Id::Address)), field.area);
    assert_eq!(screen.interface.panel_area(), None, "nothing is typed yet");

    screen.interface.typed("éstu");
    screen.interface.arrange();
    let guess = json!({ "cmd": "guess", "input": "éstu" });
    assert_eq!(screen.interface.take_requests(), [guess]);
    let place = screen.interface.panel_area().unwrap();
    assert!(place.top > field.area.bottom);
    // An answer about another text comes too late.
    for (input, address) in [("estuai", "https://late.test/"), ("éstu", "https://estu/")] {
        screen.interface.answered(
            &json!({ "type": "guess", "input": input, "address": address, "isRefused": false }),
        );
        screen.interface.arrange();
    }
    let name = |screen: &Screen, index| {
        screen
            .interface
            .part(Id::Result(index))
            .unwrap()
            .name
            .clone()
    };
    assert!(
        name(&screen, 0).starts_with("estu, "),
        "{}",
        name(&screen, 0)
    );
    assert!(
        name(&screen, 1).starts_with("Estuaire, sea.test"),
        "{}",
        name(&screen, 1)
    );

    assert!(screen.interface.field_key(FieldKey::Down, "éstu"));
    let enter = FieldKey::Enter {
        control: true,
        alt: false,
        shift: false,
    };
    assert!(screen.interface.field_key(enter, "éstu"));
    let open = json!({ "cmd": "navigate", "input": "https://sea.test/", "newTab": true, "background": true });
    assert_eq!(screen.interface.take_requests(), [open]);
    screen.interface.arrange();
    assert_eq!(
        (screen.interface.field(), screen.interface.panel_area()),
        (None, None)
    );
}

#[test]
fn escape_brings_the_address_back_then_leaves() {
    let mut screen = screen(json!({}));
    screen.interface.start_typing();
    screen.interface.typed("something");
    let turn = screen.interface.field().unwrap().turn;
    assert!(screen.interface.field_key(FieldKey::Escape, "something"));
    assert_ne!(
        screen.interface.field().unwrap().turn,
        turn,
        "the text is written again"
    );
    screen.interface.take_requests();
    assert!(
        screen
            .interface
            .field_key(FieldKey::Escape, "https://a.test/")
    );
    assert_eq!(screen.interface.field(), None);
    assert_eq!(
        screen.interface.take_requests(),
        [json!({ "cmd": "focus-page" })]
    );
}

fn new_tab(others: Value) -> Screen {
    let mut parts = json!({
        "tabs": { "active": 1, "list": [{ "id": 1, "kind": "new-tab" }] },
        "page": { "kind": "new-tab" },
    });
    let known = parts.as_object_mut().unwrap();
    known.extend(others.as_object().unwrap().clone());
    Screen::new((1280.0, 900.0), 1.0, Theme::Light, parts)
}

#[test]
fn a_new_tab_shows_the_bookmarks_and_a_place_to_search() {
    let mut screen = new_tab(json!({ "bookmarks": [
        { "id": 7, "title": "Marées", "url": "https://sea.test/", "folder": "" },
        { "id": 8, "title": "Port", "url": "https://port.test/", "folder": "Mer" },
    ] }));
    let open = |background: bool| {
        json!({
            "cmd": "navigate", "input": "https://sea.test/", "newTab": background, "background": background,
        })
    };
    assert_eq!(screen.click(Id::OpenBookmark(7)), [open(false)]);
    let (x, y) = screen.middle(Id::OpenBookmark(7));
    screen.interface.middle_clicked(x, y);
    assert_eq!(screen.interface.take_requests(), [open(true)]);
    screen.interface.arrange();
    screen.click(Id::BookmarkMenu(7));
    let line = screen.line("Supprimer");
    let remove = json!({ "cmd": "remove-bookmark", "id": 7 });
    assert_eq!(screen.click(line), [json!({ "cmd": "focus-page" }), remove]);

    screen.interface.start_typing();
    screen.interface.arrange();
    let field = screen.interface.field().unwrap();
    assert_eq!((field.text.as_str(), field.size), ("", 15.0));
    screen.interface.typed("port");
    screen.interface.arrange();
    assert!(
        screen.interface.part(Id::OpenBookmark(7)).is_none(),
        "the results take their place"
    );
    assert!(screen.interface.panel_area().unwrap().top > field.area.bottom);
}

#[test]
fn the_drawings_of_a_new_tab_stop_when_nobody_is_there() {
    let mut screen = new_tab(json!({}));
    screen.interface.set_time(14_000);
    screen.interface.arrange();
    assert!(screen.interface.next_move().is_some());
    screen.interface.set_time(16_000);
    screen.interface.arrange();
    assert_eq!(screen.interface.next_move(), None);
    screen.interface.mouse_moved(600, 400);
    screen.interface.arrange();
    screen.interface.take_changes();
    let wait = screen.interface.next_move().expect("a gesture wakes them");
    screen.interface.set_time(16_000 + u64::from(wait));
    screen.interface.arrange();
    let changes = screen.interface.take_changes();
    assert!(!changes.is_empty());
    for area in changes {
        assert!(
            area.width() <= 224 && area.height() <= 200,
            "{area:?} is more than a drawing"
        );
    }
}

/// The user turned the animations of the system off, or the page of the interface hides the bars.
#[test]
fn the_drawings_of_a_new_tab_can_be_still() {
    let mut screen = new_tab(json!({}));
    let mut wait = |change: fn(&mut Interface)| {
        change(&mut screen.interface);
        screen.interface.arrange();
        screen.interface.next_move()
    };
    assert!(wait(|_| ()).is_some());
    assert_eq!(wait(|bars| bars.set_still(true)), None);
    // One reason does not hide the other.
    assert_eq!(wait(|bars| bars.set_covered(true)), None);
    assert_eq!(wait(|bars| bars.set_covered(false)), None);
    assert!(wait(|bars| bars.set_still(false)).is_some());
    assert_eq!(wait(|bars| bars.set_covered(true)), None);
}

/// A page that loads forever, a download and the stroke: nothing moves after 15 seconds, whatever is shown.
#[test]
fn nothing_moves_by_itself_when_nobody_is_there() {
    let mut screen = screen(json!({
        "page": { "loading": true },
        "downloads": [{ "id": 1, "state": "running", "received": 10, "total": null }],
    }));
    let mut time = 0;
    while let Some(wait) = screen.interface.next_move() {
        time += u64::from(wait);
        assert!(time < 16_000, "still moving");
        screen.interface.set_time(time);
        screen.interface.arrange();
    }
    assert!(time >= 14_000, "stopped after {time} ms");
    // The same place again is not a gesture.
    let (x, y) = screen.middle(Id::Menu);
    screen.interface.mouse_moved(x, y);
    screen.interface.arrange();
    assert!(screen.interface.next_move().is_some());
    screen.interface.set_time(time + 15_500);
    screen.interface.mouse_moved(x, y);
    screen.interface.arrange();
    assert_eq!(screen.interface.next_move(), None);
}
