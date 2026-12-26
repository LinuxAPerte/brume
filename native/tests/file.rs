//! What is known of a file that can harm the computer, and what to do with it, in the list of the downloads.

mod common;

use brume_native::{Id, MenuKey, Rect, Theme};
use common::Screen;
use serde_json::{Value, json};

const HASH: &str = "3f79bb7b435b05321651daefd374cdc681dc06faa65e374e38337b88ca046dea";

fn file(id: u32, state: &str) -> Value {
    json!({
        "id": id, "name": format!("tool-{id}.exe"), "host": "sea.test", "state": state, "canHarm": true,
        "received": 1_572_864, "total": 1_572_864, "isEndKnown": true, "canResume": false, "canRetry": true,
        "inspection": { "state": "done", "sha256": HASH, "signature": { "state": "absent" } }, "isMoving": false,
        "analysis": null,
    })
}

fn with(mut file: Value, key: &str, value: Value) -> Value {
    file[key] = value;
    file
}

fn window(size: (f64, f64), scale: f64, files: &[Value], changes: Value) -> Screen {
    let mut state = json!({
        "downloads": files, "settings": { "system": "windows" }, "sandbox": "ready", "analysis": { "isOn": true },
    });
    common::merge(&mut state, changes);
    let mut screen = Screen::new(size, scale, Theme::Light, state);
    screen.interface.set_time(10_000);
    screen.interface.toggle_list();
    arrange(&mut screen);
    screen
}

fn open(files: &[Value]) -> Screen {
    window((1280.0, 800.0), 1.0, files, json!({}))
}

/// The systems draw it at once.
fn arrange(screen: &mut Screen) {
    screen.interface.arrange();
    screen.interface.drawn(false);
    screen.interface.drawn(true);
}

/// The tests name a button as the steered program does.
fn find(screen: &Screen, action: &str) -> Option<Id> {
    let name = format!("UseDownload(1, {action})");
    let mut parts = screen.interface.parts();
    let part = parts.find(|part| part.id.to_string() == name)?;
    Some(part.id)
}

fn part(screen: &Screen, action: &str) -> Id {
    find(screen, action).unwrap_or_else(|| panic!("no {action}"))
}

fn is_enabled(screen: &Screen, action: &str) -> bool {
    let id = part(screen, action);
    screen.interface.part(id).unwrap().is_enabled
}

fn current(screen: &Screen) -> Option<String> {
    let mut parts = screen.interface.parts();
    let part = parts.find(|part| part.has_keyboard)?;
    Some(part.id.to_string())
}

/// A whole click after the mouse moved there, at this time.
fn click(screen: &mut Screen, action: &str, time: u64) -> Vec<Value> {
    let (x, y) = screen.middle(part(screen, action));
    screen.interface.set_time(time);
    for x in [x - 9, x] {
        screen.interface.mouse_moved(x, y);
    }
    screen.interface.mouse_pressed(x, y);
    arrange(screen);
    screen.interface.mouse_released(x, y);
    arrange(screen);
    screen.interface.take_requests()
}

fn key(screen: &mut Screen, key: MenuKey, time: u64) -> Vec<Value> {
    screen.interface.set_time(time);
    assert!(screen.interface.key(key));
    arrange(screen);
    screen.interface.take_requests()
}

fn on_file(action: &str) -> Value {
    json!({ "cmd": "download", "id": 1, "action": action })
}

const NOTHING: [Value; 0] = [];

#[test]
fn the_user_keeps_or_deletes_a_file_that_waits() {
    let mut screen = open(&[file(1, "dangerous"), file(2, "done")]);
    assert_eq!(click(&mut screen, "Keep", 12_000), [on_file("keep")]);
    assert_eq!(click(&mut screen, "Delete", 12_100), [on_file("delete")]);
    assert_eq!(
        click(&mut screen, "CopyHash", 12_200),
        [json!({ "cmd": "analysis", "action": "copy-hash", "id": 1 })]
    );
    assert_eq!(
        click(&mut screen, "Look", 12_300),
        [json!({ "cmd": "analysis", "action": "look", "id": 1 })]
    );
    // It goes to the folder: nothing can be asked any more.
    let moving = with(file(1, "dangerous"), "isMoving", json!(true));
    screen.change("downloads", json!([moving]));
    for action in ["Keep", "Delete", "Look", "Sandbox"] {
        assert!(!is_enabled(&screen, action), "{action}");
        assert_eq!(click(&mut screen, action, 20_000), NOTHING, "{action}");
    }
}

/// A page chooses when the file arrives: the click, or the key, that is on its way was for something else.
#[test]
fn keeping_waits_for_a_user_who_has_read() {
    let mut screen = open(&[file(1, "dangerous")]);
    assert_eq!(click(&mut screen, "Keep", 10_400), NOTHING);
    // Too early: it waits longer.
    assert_eq!(click(&mut screen, "Keep", 11_800), NOTHING);
    assert_eq!(click(&mut screen, "Keep", 13_400), [on_file("keep")]);

    let mut screen = open(&[file(1, "dangerous")]);
    let is_keep = |screen: &Screen| current(screen).unwrap() == "UseDownload(1, Keep)";
    while key(&mut screen, MenuKey::Next, 10_100) == NOTHING && !is_keep(&screen) {}
    assert_eq!(key(&mut screen, MenuKey::Enter, 10_200), NOTHING);
    assert_eq!(key(&mut screen, MenuKey::Enter, 11_600), NOTHING);
    // A key that is held down never waits enough.
    for time in (11_700..20_000).step_by(100) {
        assert_eq!(key(&mut screen, MenuKey::Enter, time), NOTHING);
    }
    assert_eq!(key(&mut screen, MenuKey::Enter, 21_500), [on_file("keep")]);

    // The same for a screen reader.
    let mut screen = open(&[file(1, "dangerous")]);
    let keep = part(&screen, "Keep");
    for (time, expected) in [
        (11_000, vec![]),
        (12_400, vec![]),
        (13_900, vec![on_file("keep")]),
    ] {
        screen.interface.set_time(time);
        screen.interface.use_part(|part| part.id == keep);
        assert_eq!(screen.interface.take_requests(), expected, "at {time}");
    }
}

/// The answer is about the file that is described, and about what is known of it.
#[test]
fn keeping_waits_again_when_something_else_is_described() {
    let reading = with(
        file(1, "dangerous"),
        "inspection",
        json!({ "state": "running" }),
    );
    // The texts of this language have as many lines before and after: the button does not move.
    let english = json!({ "settings": { "language": "english" } });
    let mut screen = window((1280.0, 800.0), 1.0, &[reading], english);
    assert!(!is_enabled(&screen, "Keep") && is_enabled(&screen, "Delete"));
    assert_eq!(click(&mut screen, "Keep", 15_000), NOTHING);
    let place = screen.area(part(&screen, "Keep"));
    // It can answer under a mouse that is already there.
    screen.change("downloads", json!([file(1, "dangerous")]));
    assert!(is_enabled(&screen, "Keep"));
    assert_eq!(screen.area(part(&screen, "Keep")), place);
    assert_eq!(click(&mut screen, "Keep", 15_100), NOTHING);
    assert_eq!(click(&mut screen, "Keep", 17_000), [on_file("keep")]);

    // Another file takes the place of the first one.
    let mut screen = open(&[file(1, "dangerous")]);
    screen.interface.set_time(15_000);
    screen.change(
        "downloads",
        json!([file(2, "dangerous"), file(1, "dangerous")]),
    );
    assert_eq!(click(&mut screen, "Keep", 15_100), NOTHING);
    let other = with(file(1, "dangerous"), "name", json!("other.exe"));
    screen.interface.set_time(20_000);
    screen.change("downloads", json!([file(2, "dangerous"), other]));
    assert_eq!(click(&mut screen, "Keep", 20_100), NOTHING);
}

#[test]
fn the_sandbox_and_its_network_are_asked_each_time() {
    let mut screen = open(&[file(1, "dangerous")]);
    let opened = |network: bool| json!({ "cmd": "open-in-sandbox", "id": 1, "network": network });
    assert_eq!(click(&mut screen, "Sandbox", 11_000), NOTHING);
    // The other answers wait for this one.
    assert!(find(&screen, "Keep").is_none() && find(&screen, "Look").is_none());
    assert_eq!(current(&screen).unwrap(), "UseDownload(1, OpenSandbox)");
    assert_eq!(click(&mut screen, "Network", 11_100), NOTHING);
    assert!(
        screen
            .interface
            .part(part(&screen, "Network"))
            .unwrap()
            .is_selected
    );
    assert_eq!(click(&mut screen, "OpenSandbox", 11_200), [opened(true)]);
    assert_eq!(current(&screen).unwrap(), "UseDownload(1, Sandbox)");
    // An access is for one time only.
    key(&mut screen, MenuKey::Enter, 11_300);
    assert_eq!(key(&mut screen, MenuKey::Enter, 11_400), [opened(false)]);
    click(&mut screen, "Sandbox", 11_500);
    click(&mut screen, "Network", 11_600);
    // The sandbox does not use the proxy.
    screen.change("settings", json!({ "system": "windows", "mullvad": true }));
    assert!(!is_enabled(&screen, "Network"));
    assert_eq!(click(&mut screen, "OpenSandbox", 11_700), [opened(false)]);
    screen.change("sandbox", json!("missing"));
    click(&mut screen, "Sandbox", 11_800);
    assert!(find(&screen, "OpenSandbox").is_none());
    assert_eq!(current(&screen).unwrap(), "UseDownload(1, LeaveSandbox)");
    assert_eq!(key(&mut screen, MenuKey::Enter, 11_900), NOTHING);
    assert!(find(&screen, "Keep").is_some());
}

/// A file that was sent cannot be taken back.
#[test]
fn a_file_is_sent_after_a_second_answer() {
    let unknown = json!({ "state": "unknown", "canSend": true });
    let mut screen = open(&[with(file(1, "dangerous"), "analysis", unknown)]);
    assert!(find(&screen, "Share").is_none());
    assert_eq!(click(&mut screen, "AskToShare", 11_000), NOTHING);
    // Enter does not send it.
    assert_eq!(current(&screen).unwrap(), "UseDownload(1, LeaveSharing)");
    assert_eq!(key(&mut screen, MenuKey::Enter, 11_100), NOTHING);
    assert!(find(&screen, "Share").is_none());
    click(&mut screen, "AskToShare", 11_200);
    assert_eq!(
        click(&mut screen, "Share", 11_300),
        [json!({ "cmd": "analysis", "action": "send", "id": 1 })]
    );
    assert!(find(&screen, "Share").is_none());
}

#[test]
fn what_opens_a_page_closes_the_list() {
    let report = json!({ "state": "report", "flagged": 3, "engines": 70, "date": null });
    let mut screen = open(&[with(file(1, "dangerous"), "analysis", report)]);
    let input = format!("https://www.virustotal.com/gui/file/{HASH}");
    assert_eq!(
        click(&mut screen, "Report", 11_000),
        [json!({ "cmd": "navigate", "input": input, "newTab": true, "background": false })]
    );
    assert!(screen.interface.part(Id::ListFrame).is_none());
    screen.change("analysis", json!({ "isOn": false }));
    screen.interface.toggle_list();
    arrange(&mut screen);
    let settings = json!({ "cmd": "open", "panel": "section", "data": { "section": "analysis" } });
    assert_eq!(click(&mut screen, "Look", 12_000), [settings]);
    assert!(screen.interface.part(Id::ListFrame).is_none());
}

#[test]
fn the_details_of_a_kept_program_open_under_its_line() {
    let mut screen = open(&[file(1, "done"), file(2, "done")]);
    assert!(find(&screen, "Look").is_none());
    assert_eq!(click(&mut screen, "Details", 11_000), NOTHING);
    assert!(find(&screen, "Look").is_some() && find(&screen, "Keep").is_none());
    let others = |screen: &Screen| {
        let mut parts = screen.interface.parts();
        parts.any(|part| part.id.to_string() == "UseDownload(2, Look)")
    };
    assert!(!others(&screen));
    click(&mut screen, "Details", 11_100);
    assert!(find(&screen, "Look").is_none());
}

/// Keep and delete stay in sight, and what they hide does not answer in their place.
#[test]
fn the_answer_is_always_in_sight() {
    let report = json!({ "state": "report", "flagged": 1, "engines": 70, "date": 1_700_000_000, "localDate": 1_700_000_000 });
    let files = [
        with(file(1, "dangerous"), "analysis", report),
        file(2, "done"),
        file(3, "done"),
    ];
    let mut screen = window((560.0, 420.0), 1.0, &files, json!({}));
    let frame = screen.area(Id::ListFrame);
    let is_inside = |area: Rect| area.common(frame) == area && !area.is_empty();
    let bar = screen.area(part(&screen, "Keep"));
    let (x, y) = screen.middle(Id::ListFrame);
    screen.interface.mouse_moved(x, y);
    for _ in 0..30 {
        let bar = screen.area(part(&screen, "Keep"));
        for part in screen.interface.parts() {
            let is_of_file = part.id.to_string().starts_with("UseDownload(1, ");
            let is_answer = ["Keep)", "Delete)"]
                .iter()
                .any(|end| part.id.to_string().ends_with(end));
            if is_of_file && !is_answer && !part.area.is_empty() {
                assert!(part.area.bottom <= bar.top, "{}", part.id);
            }
        }
        if screen.area(Id::DownloadRow(1)).height() > bar.height() * 2 {
            assert!(is_inside(bar), "{bar:?}");
        }
        screen.interface.wheel_turned(0.2);
        arrange(&mut screen);
    }
    // The keyboard brings each button in sight, above the bar.
    key(&mut screen, MenuKey::First, 11_000);
    assert_eq!(current(&screen).unwrap(), "ForgetDownloads");
    let mut seen = Vec::new();
    while seen.last().map(String::as_str) != Some("UseDownload(1, Delete)") {
        key(&mut screen, MenuKey::Next, 11_000);
        let name = current(&screen).unwrap();
        let area = screen
            .interface
            .parts()
            .find(|part| part.has_keyboard)
            .unwrap()
            .area;
        assert!(is_inside(area) && area.height() >= 32, "{name}: {area:?}");
        seen.push(name);
    }
    let names = ["CopyHash", "Report", "Look", "Sandbox", "Keep", "Delete"];
    assert_eq!(seen, names.map(|name| format!("UseDownload(1, {name})")));
    assert_eq!(screen.area(part(&screen, "Keep")).height(), bar.height());
}

/// Every text and button stays inside its box, at each scale and in both languages.
#[test]
fn nothing_goes_out_of_the_panel() {
    let unknown = json!({ "state": "unknown", "canSend": true });
    let report = json!({ "state": "report", "flagged": 0, "engines": 1234, "date": 1, "localDate": 1_700_000_000 });
    let mut count = 0;
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
        for language in ["french", "english"] {
            for width in [420.0, 700.0, 1280.0] {
                for analysis in [Value::Null, unknown.clone(), report.clone()] {
                    for uses in [&[][..], &["Sandbox", "Network"], &["AskToShare"]] {
                        let files = [with(file(1, "dangerous"), "analysis", analysis.clone())];
                        let changes = json!({ "settings": { "language": language } });
                        let mut screen = window((width, 1200.0), scale, &files, changes);
                        for name in uses {
                            let Some(action) = find(&screen, name) else {
                                continue;
                            };
                            screen.interface.use_part(|part| part.id == action);
                            arrange(&mut screen);
                        }
                        let frame = screen.area(Id::ListFrame);
                        let parts = screen.interface.parts();
                        let mut areas: Vec<(String, Rect)> = Vec::new();
                        for part in parts.filter(|part| part.id.to_string().contains("(1, ")) {
                            let (name, area) = (part.id.to_string(), part.area);
                            assert!(area.common(frame) == area && !area.is_empty(), "{name}");
                            if name.starts_with("Use") {
                                for (other, place) in &areas {
                                    assert!(place.common(area).is_empty(), "{name} and {other}");
                                }
                                areas.push((name, area));
                            }
                            count += 1;
                        }
                        assert!(areas.len() >= 3);
                    }
                }
            }
        }
    }
    assert!(count > 1000);
}
