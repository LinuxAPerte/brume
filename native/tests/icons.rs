//! The icons of the bookmarks, which Brume keeps in files.

mod common;

use brume_native::{Id, Theme};
use common::Screen;
use serde_json::{Value, json};

const RED: u32 = 0x00c8_1ea0;

/// A picture of one color.
fn picture() -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, 32, 32);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    writer
        .write_image_data(&[200, 30, 160].repeat(32 * 32))
        .unwrap();
    writer.finish().unwrap();
    file
}

fn bookmarks(count: u32) -> Value {
    let bookmark = |id: u32| {
        json!({
            "id": id, "title": "Sea", "url": "https://sea.test/", "folder": "", "icon": format!("{id}.png"),
        })
    };
    (0..count).map(bookmark).collect()
}

fn new_tab(scale: f64, bookmarks: Value) -> Screen {
    let state = json!({ "page": { "kind": "new-tab" }, "bookmarks": bookmarks });
    Screen::new((1000.0, 800.0), scale, Theme::Dark, state)
}

/// Pixels of the picture on the line of a bookmark.
fn seen(screen: &Screen, id: u32) -> usize {
    let area = screen.area(Id::OpenBookmark(id));
    let rows = (area.top..area.bottom).map(|y| (y * screen.size.0) as usize);
    rows.flat_map(|start| &screen.pixels[start + area.left as usize..start + area.right as usize])
        .filter(|&&pixel| pixel & 0x00ff_ffff == RED)
        .count()
}

#[test]
fn an_icon_takes_the_place_of_the_letter() {
    for (scale, pixels) in [(1.0, 256), (1.5, 576), (2.0, 1024)] {
        let mut screen = new_tab(scale, bookmarks(2));
        let wanted: Vec<String> = screen.interface.take_wanted_icons().collect();
        assert_eq!(wanted, ["0.png", "1.png"]);
        assert_eq!((seen(&screen, 0), seen(&screen, 1)), (0, 0));
        screen
            .interface
            .set_kept_icon("0.png".to_owned(), Some(&picture()));
        // This one cannot be read: its letter stays, and nobody asks for it again and again.
        screen
            .interface
            .set_kept_icon("1.png".to_owned(), Some(b"<svg/>"));
        screen.interface.arrange();
        screen.draw_changes();
        assert_eq!((seen(&screen, 0), seen(&screen, 1)), (pixels, 0));
        assert_eq!(screen.interface.take_wanted_icons().count(), 0);
    }
}

/// Reading a thousand files would hold the first window.
#[test]
fn only_the_icons_in_sight_are_read() {
    let mut screen = new_tab(1.0, bookmarks(1000));
    let wanted = screen.interface.take_wanted_icons().count();
    assert!((10..100).contains(&wanted), "{wanted}");
    screen.move_to(Id::OpenBookmark(0));
    screen.interface.wheel_turned(100.0);
    screen.interface.arrange();
    assert!(screen.interface.take_wanted_icons().count() > 10);
}

/// A bookmark that was removed and added again can have another icon.
#[test]
fn a_removed_bookmark_loses_its_icon() {
    let mut screen = new_tab(1.0, bookmarks(1));
    let give = |screen: &mut Screen| {
        let wanted: Vec<String> = screen.interface.take_wanted_icons().collect();
        for name in &wanted {
            screen
                .interface
                .set_kept_icon(name.clone(), Some(&picture()));
        }
        wanted.len()
    };
    assert_eq!(give(&mut screen), 1);
    screen.change("bookmarks", json!([]));
    screen.change("bookmarks", bookmarks(1));
    assert_eq!(give(&mut screen), 1);
}
