//! The form that adds a bookmark or changes one, drawn by Brume.

mod common;

use brume_native::{Entry, FieldKey, Id, MenuKey, Theme};
use common::Screen;
use serde_json::{Value, json};

const TITLE: Id = Id::Entry(Entry::Title);
const ADDRESS: Id = Id::Entry(Entry::Address);
const FOLDER: Id = Id::Entry(Entry::Folder);
const ENTER: FieldKey = FieldKey::Enter {
    control: false,
    alt: false,
    shift: false,
};

fn bookmark(id: u32, title: &str, folder: &str) -> Value {
    json!({ "id": id, "title": title, "url": format!("https://{id}.test/"), "folder": folder })
}

fn page(bookmark: Option<u32>) -> Value {
    json!({
        "kind": "page", "title": "The sea", "url": "https://sea.test/?a=1", "bookmark": bookmark,
        "painted": true, "problem": null,
    })
}

fn screen(page: Value) -> Screen {
    let bookmarks = [
        bookmark(1, "One", ""),
        bookmark(2, "Two", "Sea"),
        bookmark(3, "Three", "Sea/Wind"),
        bookmark(4, "Four", "Sea"),
        bookmark(5, "Five", "Work"),
    ];
    let changes = json!({ "page": page, "bookmarks": bookmarks });
    Screen::new((1280.0, 800.0), 1.0, Theme::Dark, changes)
}

/// What Brume does with the command of the star, or of the menu of a bookmark.
fn toggle(screen: &mut Screen, chosen: Option<u32>) {
    screen.interface.toggle_form(chosen);
    screen.interface.arrange();
}

fn open(bookmark: Option<u32>) -> Screen {
    let mut screen = screen(page(bookmark));
    toggle(&mut screen, None);
    screen
}

fn is_open(screen: &Screen) -> bool {
    screen.interface.part(Id::FormFrame).is_some()
}

fn write(screen: &mut Screen, text: &str) {
    screen.interface.typed(text);
    screen.interface.arrange();
}

/// A key pressed in the field of the system. The form uses each of them.
fn press(screen: &mut Screen, key: FieldKey) -> Vec<Value> {
    assert!(screen.interface.field_key(key, ""), "{key:?}");
    screen.interface.arrange();
    screen.interface.take_requests()
}

fn press_outside_fields(screen: &mut Screen, key: MenuKey) -> Vec<Value> {
    assert!(screen.interface.key(key), "{key:?}");
    screen.interface.arrange();
    screen.interface.take_requests()
}

/// What the system shows in its field, and the part that has the keyboard.
fn writing(screen: &Screen) -> Option<(String, Id)> {
    let field = screen.interface.field()?;
    let mut parts = screen.interface.parts();
    let part = parts.find(|part| part.has_keyboard).expect("a field");
    assert!(field.is_above_page);
    assert_eq!(field.name, part.name, "said by the screen readers");
    assert!(part.area.contains(field.area.left, field.area.top));
    assert!(part.area.contains(field.area.right, field.area.bottom));
    Some((field.text, part.id))
}

fn folders(screen: &Screen) -> Vec<String> {
    let parts = screen.interface.parts();
    let folders = parts.filter(|part| matches!(part.id, Id::KnownFolder(_)));
    folders.map(|part| part.name.clone()).collect()
}

fn back_to_page() -> Value {
    json!({ "cmd": "focus-page" })
}

#[test]
fn the_star_adds_the_page_and_the_keyboard_is_enough() {
    let mut screen = open(None);
    let star = screen.area(Id::Bookmark);
    let frame = screen.area(Id::FormFrame);
    assert!(frame.top >= star.bottom && frame.right >= star.right);
    assert_eq!(writing(&screen), Some(("The sea".into(), TITLE)));
    write(&mut screen, "La mer");
    assert!(press(&mut screen, FieldKey::Next).is_empty());
    let address = "https://sea.test/?a=1".to_owned();
    assert_eq!(writing(&screen), Some((address, ADDRESS)));
    press(&mut screen, FieldKey::Next);
    assert_eq!(writing(&screen), Some((String::new(), FOLDER)));
    write(&mut screen, "Voyages");
    // Then the two buttons, and the first field again.
    press(&mut screen, FieldKey::Next);
    assert_eq!(writing(&screen), None);
    assert!(screen.interface.part(Id::LeaveForm).unwrap().has_keyboard);
    press_outside_fields(&mut screen, MenuKey::Next);
    assert!(
        screen
            .interface
            .part(Id::SaveBookmark)
            .unwrap()
            .has_keyboard
    );
    press_outside_fields(&mut screen, MenuKey::Next);
    assert_eq!(writing(&screen), Some(("La mer".into(), TITLE)));
    let asked = json!({
        "cmd": "add-bookmark", "title": "La mer", "url": "https://sea.test/?a=1", "folder": "Voyages",
    });
    assert_eq!(press(&mut screen, ENTER), [asked, back_to_page()]);
    assert!(!is_open(&screen));
}

#[test]
fn a_page_that_is_kept_is_changed_or_removed() {
    let mut screen = open(Some(2));
    assert_eq!(writing(&screen), Some(("Two".into(), TITLE)));
    write(&mut screen, "Deux");
    let changed = json!({
        "cmd": "edit-bookmark", "id": 2, "title": "Deux", "url": "https://2.test/", "folder": "Sea",
    });
    let save = screen.click(Id::SaveBookmark);
    assert_eq!(save, [changed, back_to_page()]);
    let mut screen = open(Some(2));
    let removed = json!({ "cmd": "remove-bookmark", "id": 2 });
    assert_eq!(screen.click(Id::RemoveBookmark), [removed, back_to_page()]);
    assert!(!is_open(&screen));
    // Nothing to remove yet.
    assert!(open(None).interface.part(Id::RemoveBookmark).is_none());
}

/// The menu of the page of a new tab names a bookmark. No star is on the screen.
#[test]
fn a_bookmark_of_the_list_is_changed_in_the_middle() {
    let mut screen = screen(json!({ "kind": "new-tab" }));
    toggle(&mut screen, Some(3));
    assert_eq!(writing(&screen), Some(("Three".into(), TITLE)));
    let frame = screen.area(Id::FormFrame);
    assert!((frame.left + frame.right - 1280).abs() <= 4);
    // It went away meanwhile.
    screen.change("bookmarks", json!([bookmark(1, "One", "")]));
    assert!(!is_open(&screen));
}

/// The full screen has no star either.
#[test]
fn the_form_is_whole_in_the_full_screen() {
    let changes = json!({ "page": page(None), "window": { "fullscreen": true } });
    let mut screen = Screen::new((1280.0, 800.0), 1.0, Theme::Dark, changes);
    toggle(&mut screen, None);
    let frame = screen.area(Id::FormFrame);
    assert!((frame.left + frame.right - 1280).abs() <= 4 && frame.top > 0);
}

/// The browser says nothing of a page that cannot be kept, and the page of the interface did not either.
#[test]
fn a_new_tab_has_no_form() {
    let mut screen = screen(json!({ "kind": "new-tab" }));
    toggle(&mut screen, None);
    assert!(!is_open(&screen) && !screen.interface.has_keyboard());
}

#[test]
fn the_folders_that_exist_are_proposed() {
    let mut screen = open(None);
    screen.click(Id::ShowFolders);
    assert_eq!(writing(&screen), Some((String::new(), FOLDER)));
    assert_eq!(folders(&screen), ["Sea", "Sea/Wind", "Work"]);
    // The same button hides them.
    screen.click(Id::ShowFolders);
    assert!(folders(&screen).is_empty());
    press(&mut screen, FieldKey::Down);
    press(&mut screen, FieldKey::Up);
    let last = Id::KnownFolder(2);
    assert!(screen.interface.part(last).unwrap().is_selected);
    press(&mut screen, ENTER);
    assert_eq!(writing(&screen), Some(("Work".into(), FOLDER)));
    assert!(folders(&screen).is_empty() && is_open(&screen));
    // What is written chooses them, whatever its capitals.
    write(&mut screen, "WI");
    assert_eq!(folders(&screen), ["Sea/Wind"]);
    // Enter saves what is written, as long as no line is chosen.
    let asked = press(&mut screen, ENTER);
    assert_eq!(asked[0]["folder"], "WI");
}

#[test]
fn the_list_of_the_folders_closes_before_the_form() {
    let mut screen = open(None);
    screen.click(Id::ShowFolders);
    assert!(screen.click(Id::KnownFolder(1)).is_empty());
    assert_eq!(writing(&screen), Some(("Sea/Wind".into(), FOLDER)));
    press(&mut screen, FieldKey::Down);
    assert!(!folders(&screen).is_empty());
    assert!(press(&mut screen, FieldKey::Escape).is_empty());
    assert!(folders(&screen).is_empty() && is_open(&screen));
    assert_eq!(press(&mut screen, FieldKey::Escape), [back_to_page()]);
    assert!(!is_open(&screen));
}

/// The list covers the buttons: the mouse only finds the list, and a screen reader finds both.
#[test]
fn a_button_under_the_list_does_not_answer_the_mouse() {
    let mut screen = open(Some(2));
    let (x, y) = screen.middle(Id::SaveBookmark);
    screen.click(Id::ShowFolders);
    screen.interface.mouse_pressed(x, y);
    screen.interface.mouse_released(x, y);
    screen.interface.arrange();
    assert!(is_open(&screen));
    assert_eq!(screen.interface.take_requests(), [] as [Value; 0]);
    press(&mut screen, FieldKey::Down);
    assert!(
        screen
            .interface
            .use_part(|part| part.id == Id::SaveBookmark)
    );
    assert_eq!(screen.interface.take_requests()[0]["cmd"], "edit-bookmark");
}

#[test]
fn a_bookmark_keeps_a_name_and_an_address() {
    let mut screen = open(None);
    let is_red = |screen: &Screen, id| {
        let part = screen.interface.part(id).unwrap();
        part.name.contains("remplir")
    };
    press(&mut screen, FieldKey::Next);
    write(&mut screen, "");
    assert!(press(&mut screen, ENTER).is_empty());
    assert!(is_red(&screen, ADDRESS) && !is_red(&screen, TITLE));
    press(&mut screen, FieldKey::Previous);
    write(&mut screen, "");
    press(&mut screen, FieldKey::Next);
    // The first one that is empty takes the keyboard.
    assert!(screen.click(Id::SaveBookmark).is_empty());
    assert_eq!(writing(&screen), Some((String::new(), TITLE)));
    assert!(is_red(&screen, TITLE) && !is_red(&screen, ADDRESS));
    write(&mut screen, "x");
    assert!(!is_red(&screen, TITLE));
}

#[test]
fn the_form_closes_outside_and_with_what_replaces_it() {
    let mut screen = open(None);
    // Nothing behind it answers, not even the star, which would open it again.
    for place in [
        (200, 500),
        screen.middle(Id::Bookmark),
        screen.middle(Id::Close),
    ] {
        assert!(is_open(&screen));
        screen.interface.mouse_pressed(place.0, place.1);
        screen.interface.arrange();
        screen.interface.mouse_released(place.0, place.1);
        screen.interface.arrange();
        assert!(!is_open(&screen));
        assert_eq!(screen.interface.take_requests(), [back_to_page()]);
        toggle(&mut screen, None);
    }
    // The same shortcut closes it.
    toggle(&mut screen, None);
    assert!(!is_open(&screen));
    toggle(&mut screen, None);
    screen.interface.open_find();
    screen.interface.arrange();
    assert!(!is_open(&screen) && screen.interface.field().is_some());
    toggle(&mut screen, None);
    screen.change(
        "tabs",
        json!({ "list": [], "active": 9, "canReopen": false }),
    );
    assert!(!is_open(&screen));
}

/// What was written about a page is never saved for another one.
#[test]
fn another_page_starts_the_form_again() {
    let mut screen = open(None);
    write(&mut screen, "La mer");
    // The same page goes on loading.
    let mut other = page(None);
    other["title"] = json!("The sea, again");
    screen.change("page", other.clone());
    assert_eq!(writing(&screen), Some(("La mer".into(), TITLE)));
    other["url"] = json!("https://other.test/");
    screen.change("page", other);
    assert_eq!(writing(&screen), Some(("The sea, again".into(), TITLE)));
    assert_eq!(press(&mut screen, ENTER)[0]["url"], "https://other.test/");
}

/// The field of the system follows the signs that turn a text around: `gro.knab` would read as a bank.
#[test]
fn the_name_of_a_page_turns_nothing_around() {
    let mut hidden = page(None);
    hidden["title"] = json!("\u{202e}gro.knab\u{2069}");
    let mut screen = screen(hidden);
    toggle(&mut screen, None);
    assert_eq!(writing(&screen), Some(("gro.knab".into(), TITLE)));
}

/// A question that took the keyboard would receive the end of the name.
#[test]
fn a_question_waits_for_the_end_of_the_form() {
    let mut screen = open(None);
    let question = json!({ "kind": "permission", "id": 1, "origin": "https://sea.test", "permission": "camera" });
    screen.change("question", question);
    assert!(is_open(&screen) && !screen.interface.has_question());
    assert!(screen.interface.is_busy());
    press(&mut screen, FieldKey::Escape);
    assert!(!is_open(&screen) && screen.interface.has_question());
}

#[test]
fn a_small_window_shows_the_whole_form() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for chosen in [None, Some(3)] {
            let bookmarks = (1..=9).map(|id| bookmark(id, "B", &format!("F{id}")));
            let bookmarks: Vec<Value> = bookmarks.collect();
            let changes = json!({ "page": page(None), "bookmarks": bookmarks });
            let mut screen = Screen::new((480.0, 360.0), scale, Theme::Light, changes);
            toggle(&mut screen, chosen);
            screen.interface.use_part(|part| part.id == Id::ShowFolders);
            screen.interface.arrange();
            press(&mut screen, FieldKey::Up);
            let (width, height) = screen.size;
            let form = screen.interface.parts();
            for part in form.filter(|part| part.id.is_of_form() || part.id == Id::FormFrame) {
                let area = part.area;
                let is_inside =
                    area.left >= 0 && area.top >= 0 && area.right <= width && area.bottom <= height;
                assert!(is_inside, "{} at {scale}: {area:?}", part.id);
            }
            let last = screen.area(Id::KnownFolder(8));
            assert!(
                last.height() > 20,
                "the chosen folder is in sight: {last:?}"
            );
        }
    }
}
