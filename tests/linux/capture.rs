//! The picture of a page that the user asks for, taken by the other engine.

use std::{io::Cursor, thread};

use serde_json::json;

use crate::{
    desk::{Desk, GESTURE},
    harness::wait_until,
    server::{Answer, Site},
};

/// Taller than the window: only the picture of the whole page has its end.
const PAGE: &str = "<!doctype html><title>Page</title><style>body { margin: 0 }
div { height: 1500px; background: #00ff00 } div + div { background: #0000ff }</style><div></div><div></div>";

/// The keys that go from the open card to its button "Save".
fn saved(keys: &[&str]) -> (u32, u32, Vec<[u8; 3]>) {
    let site = Site::start(&[("/", Answer::Page(PAGE))]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/") == 1);
    thread::sleep(GESTURE);
    desk.key("ctrl+k");
    desk.write("Capture the page");
    thread::sleep(GESTURE);
    desk.key("Return");
    thread::sleep(GESTURE);
    for key in keys {
        desk.key(key);
        thread::sleep(GESTURE / 3);
    }
    desk.key("Return");
    let name = || {
        desk.received()
            .into_iter()
            .find(|name| name.ends_with(".png"))
    };
    wait_until("the picture", || name().is_some());
    let mut read = None;
    wait_until("the picture is whole", || {
        let mut reader = png::Decoder::new(Cursor::new(desk.content(&name().unwrap())))
            .read_info()
            .ok();
        read = reader.as_mut().and_then(|reader| {
            let mut colors = vec![0; reader.output_buffer_size()?];
            let info = reader.next_frame(&mut colors).ok()?;
            let step = info.color_type.samples();
            let colors = colors.chunks(step).map(|one| [one[0], one[1], one[2]]);
            Some((info.width, info.height, colors.collect()))
        });
        read.is_some()
    });
    read.unwrap()
}

#[test]
fn what_is_seen_becomes_a_picture() {
    let (width, height, colors) = saved(&["Tab", "Tab", "Tab", "Tab"]);
    assert!(
        width > 600 && (400..1500).contains(&height),
        "{width} × {height}"
    );
    assert_eq!(colors[0], [0, 255, 0]);
    // Neither the card nor the interface.
    assert!(colors.iter().filter(|color| **color == [0, 255, 0]).count() > colors.len() * 9 / 10);
}

#[test]
fn the_whole_page_becomes_a_picture() {
    let (_, height, colors) = saved(&["Tab", "Right", "Tab", "Tab", "Tab"]);
    assert_eq!(height, 3000);
    assert_eq!(
        (colors[0], *colors.last().unwrap()),
        ([0, 255, 0], [0, 0, 255])
    );
}
