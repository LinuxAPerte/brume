//! What a page looked like, while its view is opened again.

mod common;

use brume_native::{Id, Interface, Theme};
use common::Screen;
use serde_json::{Value, json};

/// The top half is red, and the other one is blue.
const FILE: &[u8] = include_bytes!("pictures/page.jpg");
const TOP: u32 = 0xffa0_2040;
const REST: u32 = 0xff20_60a0;

fn page(picture: Option<u32>) -> Value {
    json!({ "kind": "page", "url": "https://sea.test/", "painted": picture.is_none(), "picture": picture })
}

fn screen() -> Screen {
    let state = json!({
        "tabs": { "active": 7, "list": [{ "id": 7, "kind": "page" }] },
        "page": page(Some(3)),
        "window": { "focused": true },
    });
    Screen::new((1280.0, 800.0), 1.0, Theme::Light, state)
}

fn give(screen: &mut Screen, file: &[u8]) {
    screen.interface.set_picture((7, 3), file);
    screen.interface.arrange();
    screen.draw_changes();
}

/// A JPEG file does not keep the exact colours.
fn is_near(color: u32, wanted: u32) -> bool {
    let bytes = color.to_be_bytes().into_iter().zip(wanted.to_be_bytes());
    bytes
        .into_iter()
        .all(|(one, other)| one.abs_diff(other) < 12)
}

fn asks_to_leave(interface: &mut Interface) -> bool {
    let requests = interface.take_requests();
    requests.contains(&json!({ "cmd": "leave-picture" }))
}

#[test]
fn it_covers_the_place_of_the_page_until_the_page_is_drawn() {
    let mut screen = screen();
    assert_eq!(screen.interface.missing_picture(), Some((7, 3)));
    assert!(screen.interface.panel_area().is_none());
    give(&mut screen, FILE);
    assert_eq!(screen.interface.missing_picture(), None);
    // Also above the page, which can be drawn before it is where the user was.
    let place = screen.interface.page_area();
    assert_eq!(screen.interface.panel_area(), Some(place));
    let color = |screen: &Screen, x: i32, y: i32| screen.pixels[(y * screen.size.0 + x) as usize];
    for x in [place.left + 1, place.right - 2] {
        assert!(is_near(color(&screen, x, place.top + 1), TOP));
        assert!(is_near(color(&screen, x, place.bottom - 2), REST));
    }

    screen.change("page", page(None));
    screen.draw_changes();
    assert!(screen.interface.panel_area().is_none());
    assert!(!is_near(color(&screen, place.left + 1, place.top + 1), TOP));
}

/// The first press or move is for the page.
#[test]
fn it_leaves_its_place_as_soon_as_the_user_uses_it() {
    let mut screen = screen();
    give(&mut screen, FILE);
    assert!(screen.interface.is_panel_used(), "the page gets no click");
    let place = screen.interface.page_area();
    let (x, y) = (place.left + 50, place.top + 50);
    screen.interface.mouse_moved(x, y);
    assert!(!asks_to_leave(&mut screen.interface));
    screen.interface.wheel_turned(1.0);
    assert!(asks_to_leave(&mut screen.interface));
    screen.interface.mouse_pressed(x, y);
    assert!(asks_to_leave(&mut screen.interface));
}

#[test]
fn what_the_user_opens_is_above_it() {
    let mut screen = screen();
    give(&mut screen, FILE);
    screen.interface.open_palette();
    screen.interface.arrange();
    assert!(screen.interface.part(Id::PaletteFrame).is_some());
    assert!(screen.interface.part(Id::PagePicture).is_none());
    screen.interface.close_panels();
    screen.interface.arrange();
    assert!(screen.interface.part(Id::PagePicture).is_some());
}

#[test]
fn a_damaged_file_is_left_out() {
    let mut screen = screen();
    give(&mut screen, &FILE[..FILE.len() / 4]);
    assert_eq!(screen.interface.missing_picture(), None, "it is asked once");
    assert!(screen.interface.panel_area().is_none());
}
