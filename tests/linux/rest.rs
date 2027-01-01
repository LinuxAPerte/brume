//! A window that nobody touches does nothing.

use std::{fs, thread, time::Duration};

use serde_json::json;

use crate::{
    desk::Desk,
    harness::wait_until,
    server::{Answer, Site},
};

#[test]
fn the_drawings_stop_when_nobody_is_there_and_start_again_with_the_mouse() {
    let site = Site::start(&[("/", Answer::Page("<title>First</title>"))]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/") > 0);
    // The browser takes this key before the interface.
    desk.key("ctrl+t");
    wait_until("the strokes are alive", || desk.welcomes());
    thread::sleep(Duration::from_secs(17));
    assert!(!desk.changes(), "nobody looks");
    // Under what is watched: the arrow of the mouse is on the screen too.
    desk.point(640, 500);
    // The large stroke is only drawn once.
    wait_until("somebody is back", || desk.draws());
    thread::sleep(Duration::from_secs(17));
    assert!(!desk.changes(), "nobody looks any more");
    desk.key("a");
    wait_until("the caret blinks again", || desk.changes());
    desk.key("ctrl+t");
    wait_until("another tab", || desk.welcomes());
}

/// Both interfaces follow the system.
#[test]
fn the_drawings_are_still_when_the_desktop_has_no_animations() {
    /// Of the hills.
    const BLUE: [u8; 3] = [0x1f, 0x3d, 0xf0];
    for interface in ["--web", "--native"] {
        for is_still in [true, false] {
            let desk = if is_still {
                Desk::start_still(&[interface], "")
            } else {
                Desk::start_with(&[interface], &json!({}), "")
            };
            wait_until("the coast", || desk.pixels(BLUE).len() > 20_000);
            thread::sleep(Duration::from_secs(2));
            // A gesture wakes the drawings, which stop when nobody is there.
            desk.point(640, 500);
            let is_drawn = desk.welcomes() || desk.draws();
            assert_eq!(is_drawn, !is_still, "{interface}");
        }
    }
}

/// The mist of the simple style, on a computer without a graphics card like the ones of these tests: its processor would
/// do nothing else. The caret of the field still blinks above it.
#[test]
fn the_mist_is_a_still_picture_without_a_graphics_card() {
    if fs::read_dir("/dev/dri").is_ok() {
        return eprintln!("not tried: this computer has a graphics card");
    }
    // Without the opening, which is played once. The bars that Brume draws itself have a still picture everywhere.
    let version = env!("CARGO_PKG_VERSION");
    let settings = json!({ "style": "simple", "welcomed": true, "arrived": version });
    let desk = Desk::start_with(&["--web", "--steered"], &settings, "");
    wait_until("the interface", || {
        desk.state()["settings"]["hasNoCard"] == true
    });
    thread::sleep(Duration::from_secs(4));
    // A gesture wakes the mist where it can move.
    desk.point(640, 700);
    thread::sleep(Duration::from_secs(1));
    assert!(!desk.moves());
    assert!(!desk.draws());
}
