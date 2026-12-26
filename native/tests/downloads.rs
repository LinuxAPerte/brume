//! The list of the downloads, drawn by Brume.

mod common;

use brume_native::{Id, MenuKey, Theme};
use common::Screen;
use serde_json::{Value, json};

fn file(id: u32, state: &str) -> Value {
    json!({
        "id": id, "name": format!("file-{id}.pdf"), "host": "sea.test", "state": state, "canHarm": false,
        "received": 1_572_864, "total": 12_582_912, "isEndKnown": true, "canResume": false, "canRetry": true,
        "inspection": null, "isMoving": false,
    })
}

fn program(id: u32) -> Value {
    let mut program = file(id, "done");
    program["canHarm"] = json!(true);
    program
}

fn open(files: &[Value]) -> Screen {
    let changes = json!({ "downloads": files, "settings": { "system": "windows" } });
    let mut screen = Screen::new((1280.0, 800.0), 1.0, Theme::Dark, changes);
    toggle(&mut screen);
    screen
}

/// What Brume does with the command of the button.
fn toggle(screen: &mut Screen) {
    screen.interface.toggle_list();
    screen.interface.arrange();
}

/// The part of the list that has this action. The tests name it as the steered program does.
fn part(screen: &Screen, name: &str) -> Id {
    let mut parts = screen.interface.parts();
    let part = parts.find(|part| part.id.to_string() == name);
    part.unwrap_or_else(|| panic!("no {name}")).id
}

fn is_open(screen: &Screen) -> bool {
    let mut parts = screen.interface.parts();
    parts.any(|part| part.id == Id::ListFrame)
}

fn current(screen: &Screen) -> Option<String> {
    let mut parts = screen.interface.parts();
    let part = parts.find(|part| part.has_keyboard)?;
    Some(part.id.to_string())
}

fn key(screen: &mut Screen, key: MenuKey) -> Vec<Value> {
    assert!(screen.interface.key(key));
    screen.interface.arrange();
    screen.interface.take_requests()
}

fn use_file(id: u32, action: &str) -> Value {
    json!({ "cmd": "download", "id": id, "action": action })
}

#[test]
fn the_buttons_of_each_file_ask_what_they_say() {
    let mut screen = open(&[file(3, "running"), file(2, "failed"), file(1, "done")]);
    for (name, wanted) in [
        ("UseDownload(3, Pause)", use_file(3, "pause")),
        ("UseDownload(3, Cancel)", use_file(3, "cancel")),
        ("UseDownload(2, Retry)", use_file(2, "retry")),
        ("UseDownload(2, Forget)", use_file(2, "forget")),
        ("Download(1)", use_file(1, "open")),
        ("UseDownload(1, Reveal)", use_file(1, "reveal")),
        ("ForgetDownloads", json!({ "cmd": "forget-downloads" })),
    ] {
        let id = part(&screen, name);
        assert_eq!(screen.click(id), [wanted], "{name}");
        assert!(is_open(&screen), "{name}");
    }
    // A file that is not there yet cannot be opened by its name.
    let id = part(&screen, "Download(3)");
    assert_eq!(screen.click(id), [] as [Value; 0]);
}

/// A click next to a small button must not open the file.
#[test]
fn only_the_name_opens_the_file() {
    let mut screen = open(&[file(1, "done")]);
    let button = part(&screen, "UseDownload(1, Forget)");
    let area = screen.area(button);
    let row = screen.area(Id::DownloadRow(1));
    assert!(row.bottom > area.bottom + 2);
    let (x, y) = ((area.left + area.right) / 2, area.bottom + 2);
    screen.interface.mouse_pressed(x, y);
    screen.interface.mouse_released(x, y);
    assert_eq!(screen.interface.take_requests(), [] as [Value; 0]);
}

#[test]
fn a_program_is_shown_in_its_folder_and_never_opened() {
    let mut screen = open(&[program(1)]);
    let name = part(&screen, "Download(1)");
    assert_eq!(screen.click(name), [use_file(1, "reveal")]);
    assert!(
        !screen
            .interface
            .parts()
            .any(|part| part.id.to_string().contains("Open)"))
    );
}

#[test]
fn the_list_closes_outside_with_escape_and_with_its_button() {
    let mut screen = open(&[file(1, "done")]);
    let area = screen.area(Id::ListFrame);
    // Nothing behind it answers, not even its own button, which would open it again.
    for place in [
        (area.left - 60, area.top + 40),
        screen.middle(Id::Downloads),
        screen.middle(Id::Close),
    ] {
        assert!(is_open(&screen));
        screen.interface.mouse_pressed(place.0, place.1);
        screen.interface.arrange();
        screen.interface.mouse_released(place.0, place.1);
        screen.interface.arrange();
        assert!(!is_open(&screen));
        assert_eq!(
            screen.interface.take_requests(),
            [json!({ "cmd": "focus-page" })]
        );
        toggle(&mut screen);
    }
    assert_eq!(
        key(&mut screen, MenuKey::Close),
        [json!({ "cmd": "focus-page" })]
    );
    assert!(!is_open(&screen));
    let button = Id::Downloads;
    assert_eq!(
        screen.click(button),
        [json!({ "cmd": "open", "panel": "downloads" })]
    );
    toggle(&mut screen);
    assert!(is_open(&screen));
    toggle(&mut screen);
    assert!(!is_open(&screen));
}

#[test]
fn the_keyboard_goes_through_the_files_and_stays_when_one_goes_away() {
    let mut screen = open(&[file(3, "running"), file(2, "done"), file(1, "done")]);
    assert_eq!(current(&screen), None);
    let mut seen = Vec::new();
    for _ in 0..4 {
        key(&mut screen, MenuKey::Next);
        seen.push(current(&screen).unwrap());
    }
    let first = [
        "ForgetDownloads",
        "UseDownload(3, Pause)",
        "UseDownload(3, Cancel)",
        "Download(2)",
    ];
    assert_eq!(seen, first);
    // One line at a time.
    key(&mut screen, MenuKey::Down);
    assert_eq!(current(&screen).unwrap(), "Download(1)");
    key(&mut screen, MenuKey::Down);
    assert_eq!(current(&screen).unwrap(), "ForgetDownloads");
    key(&mut screen, MenuKey::Up);
    assert_eq!(current(&screen).unwrap(), "Download(1)");
    key(&mut screen, MenuKey::Up);
    key(&mut screen, MenuKey::Next);
    key(&mut screen, MenuKey::Next);
    assert_eq!(key(&mut screen, MenuKey::Enter), [use_file(2, "forget")]);
    screen.change("downloads", json!([file(3, "running"), file(1, "done")]));
    assert_eq!(current(&screen).unwrap(), "UseDownload(1, Forget)");
    screen.change("downloads", json!([]));
    assert_eq!(current(&screen), None);
    assert_eq!(key(&mut screen, MenuKey::Down), [] as [Value; 0]);
}

#[test]
fn a_long_list_is_scrolled_by_the_wheel_and_by_the_keyboard() {
    let files: Vec<Value> = (1..=40).rev().map(|id| file(id, "done")).collect();
    let mut screen = open(&files);
    let frame = screen.area(Id::ListFrame);
    assert!(frame.bottom <= screen.size.1 - 16);
    let last = part(&screen, "Download(1)");
    assert!(screen.area(last).is_empty());
    let (x, y) = screen.middle(Id::ListFrame);
    screen.interface.mouse_moved(x, y);
    for _ in 0..60 {
        screen.interface.wheel_turned(1.0);
        screen.interface.arrange();
    }
    assert!(!screen.area(last).is_empty());
    key(&mut screen, MenuKey::First);
    key(&mut screen, MenuKey::Down);
    let first = part(&screen, "Download(40)");
    assert_eq!(screen.area(first).height(), 38);
    // A screen reader uses a line that is out of sight.
    assert!(screen.area(last).is_empty());
    assert!(screen.interface.use_part(|part| part.id == last));
    assert_eq!(screen.interface.take_requests(), [use_file(1, "open")]);
}

/// The full screen hides its button.
#[test]
fn without_its_button_it_is_in_the_middle() {
    let mut screen = open(&[file(1, "done")]);
    screen.change("window", json!({ "fullscreen": true, "focused": true }));
    let frame = screen.area(Id::ListFrame);
    assert_eq!(frame.left + frame.right, screen.size.0);
    assert!(frame.top > 100 && frame.bottom < screen.size.1);
}

/// The end of the name tells what the file is.
#[test]
fn a_long_name_is_never_cut() {
    let mut long = file(1, "done");
    long["name"] = json!("a-very-long-name-".repeat(12) + "invoice.pdf");
    let screen = open(&[long]);
    let area = screen.area(part(&screen, "Download(1)"));
    assert!(area.height() > 100);
    let shown = screen
        .interface
        .parts()
        .find(|part| part.id == Id::Download(1));
    assert!(shown.unwrap().name.contains("invoice.pdf, 1,5"));
}

#[test]
fn a_lost_file_is_said_until_the_list_was_open() {
    let name = |screen: &Screen| screen.interface.part(Id::Downloads).unwrap().name.clone();
    let mut screen = open(&[file(1, "running")]);
    toggle(&mut screen);
    let usual = name(&screen);
    screen.change("downloads", json!([file(1, "failed")]));
    let broken = name(&screen);
    assert_ne!(broken, usual);
    toggle(&mut screen);
    assert_eq!(name(&screen), usual);
    toggle(&mut screen);
    assert_eq!(name(&screen), usual);
    screen.change(
        "downloads",
        json!([file(2, "disk-error"), file(1, "failed")]),
    );
    assert_eq!(name(&screen), broken);
    // The page of the interface can show them too.
    screen.interface.read_failures();
    screen.interface.arrange();
    assert_eq!(name(&screen), usual);
}

/// A page cannot close what the user looks at, but the user can always leave.
#[test]
fn a_question_waits_for_the_end_of_the_list_and_leaving_does_not() {
    let mut screen = open(&[file(1, "running")]);
    let camera = json!({ "kind": "permission", "id": 4, "origin": "https://sea.test", "permission": "camera" });
    screen.change("question", camera);
    assert!(is_open(&screen) && !screen.interface.has_question());
    screen.change("question", json!({ "kind": "leaving", "count": 1 }));
    assert!(!is_open(&screen) && screen.interface.has_question());
}

/// Nothing wakes up for a list that does not move, nor when nobody is there.
#[test]
fn only_an_unknown_size_moves() {
    let mut unknown = file(1, "running");
    unknown["total"] = Value::Null;
    let mut screen = open(&[file(1, "done")]);
    screen.interface.set_still(true);
    screen.change("downloads", json!([unknown]));
    let changes = screen.interface.take_panel_changes();
    assert!(!changes.is_empty());
    screen.interface.arrange();
    assert!(screen.interface.take_panel_changes().is_empty());
}
