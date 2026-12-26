//! The form of a bookmark that Brume draws itself, with the option `--native`.

use serde_json::{Value, json};

use crate::{
    desk::Desk,
    harness::wait_until,
    native::{has_part, start, views},
    server::{Answer, ICON, Site},
};

fn site() -> Site {
    let page = "<style>html { background: #00aa00 }</style><title>First</title>";
    Site::start(&[("/", Answer::Page(page)), ("/favicon.ico", Answer::Icon)])
}

fn is_open(desk: &Desk) -> bool {
    has_part(desk, "FormFrame")
}

/// What Brume wrote on the disk: the name, the address and the folder of each bookmark.
fn kept(desk: &Desk) -> Value {
    let items = desk.stored("bookmarks.json")["items"].take();
    let items = items.as_array().cloned().unwrap_or_default();
    let texts = |item: &Value| json!([item["title"], item["url"], item["folder"]]);
    items.iter().map(texts).collect()
}

/// The form is closed before the file is written.
fn wait_for(desk: &Desk, bookmarks: &Value) {
    wait_until(&bookmarks.to_string(), || {
        !is_open(desk) && kept(desk) == *bookmarks
    });
}

fn open(desk: &Desk) {
    desk.key("ctrl+d");
    wait_until("the form", || is_open(desk));
}

/// The keyboard goes from a field to the next one, and what it writes stays there. The page of the interface never comes.
#[test]
fn a_bookmark_is_added_changed_and_removed_with_the_keyboard() {
    let site = site();
    let desk = start(&site, &["--native"]);
    open(&desk);
    desk.key("Return");
    wait_for(&desk, &json!([["First", site.url("/"), ""]]));

    open(&desk);
    for (text, next) in [
        ("La mer", "Tab"),
        ("https://kept.example/", "Tab"),
        ("Voyages", "Return"),
    ] {
        desk.key("ctrl+a");
        desk.write(text);
        desk.key(next);
    }
    let changed = json!(["La mer", "https://kept.example/", "Voyages"]);
    wait_for(&desk, &json!([changed]));

    // The page is not kept any more: the form adds it, in a folder that is there.
    open(&desk);
    desk.key("Tab");
    desk.key("Tab");
    desk.key("Down");
    wait_until("the folders", || has_part(&desk, "KnownFolder(0)"));
    desk.key("Down");
    desk.key("Return");
    assert!(is_open(&desk), "Enter took the folder");
    desk.key("Return");
    let added = json!(["First", site.url("/"), "Voyages"]);
    wait_for(&desk, &json!([changed, added]));

    // Its three fields, then the button that removes it.
    open(&desk);
    (0..3).for_each(|_| desk.key("Tab"));
    desk.key("Return");
    wait_for(&desk, &json!([changed]));
    assert_eq!(views(&desk), 1, "only the page");
}

#[test]
fn a_bookmark_is_added_with_the_mouse_and_left_with_a_click() {
    let site = site();
    let desk = start(&site, &["--native"]);
    desk.click_on_part("Bookmark");
    wait_until("the form", || is_open(&desk));
    // A field takes the keyboard with a click, as in a page.
    desk.click_on_part("Entry(Folder)");
    desk.write("Mer");
    desk.click_on_part("Entry(Title)");
    desk.key("ctrl+a");
    desk.write("Phare");
    desk.click_on_part("SaveBookmark");
    wait_for(&desk, &json!([["Phare", site.url("/"), "Mer"]]));

    // The list of a new tab changes it in the middle of the page.
    let id = desk.state()["bookmarks"][0]["id"].clone();
    desk.key("ctrl+t");
    let (line, button) = (format!("OpenBookmark({id})"), format!("BookmarkMenu({id})"));
    wait_until("the new tab", || has_part(&desk, &line));
    // The icon that the site gave, at the size of the text. The one of the tab is far above.
    let (x, y) = desk.middle_of(&line);
    wait_until("the icon", || {
        let icon = desk.pixels(ICON).into_iter();
        icon.filter(|at| at.1.abs_diff(y) < 16).count() == 256
    });
    // The button of the menu comes under the pointer.
    desk.point(x, y);
    wait_until("the button of the menu", || has_part(&desk, &button));
    desk.click_on_part(&button);
    wait_until("the menu", || has_part(&desk, "MenuLine(4)"));
    desk.click_on_part("MenuLine(4)");
    wait_until("the form of the list", || is_open(&desk));
    desk.key("ctrl+a");
    desk.write("Lampe");
    desk.key("Return");
    wait_for(&desk, &json!([["Lampe", site.url("/"), "Mer"]]));

    // Nothing is changed without the button.
    desk.key("ctrl+w");
    desk.click_on_part("Bookmark");
    wait_until("the form again", || is_open(&desk));
    desk.write("Lost");
    desk.click_on_page(1);
    wait_for(&desk, &json!([["Lampe", site.url("/"), "Mer"]]));
    assert_eq!(views(&desk), 1, "only the page");
}
