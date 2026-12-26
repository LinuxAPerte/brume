//! The list of the downloads that Brume draws itself, with the option `--native`.

use std::{thread, time::Duration};

use serde_json::{Value, json};

use crate::{
    desk::Desk,
    harness::wait_until,
    native::{has_part, start, views},
    server::{Answer, Site},
};

/// A click anywhere saves the file of this name.
fn site(link: &'static str) -> Site {
    Site::start(&[
        ("/", Answer::Page(link)),
        ("/file", Answer::Page("<title>File</title>")),
    ])
}

fn files(desk: &Desk) -> Vec<Value> {
    let list = desk.state()["downloads"].take();
    list.as_array().cloned().unwrap_or_default()
}

fn is_open(desk: &Desk) -> bool {
    has_part(desk, "ListFrame")
}

/// It opens at once, and costs no page of the interface. What its buttons do is what the user finds in the folder.
#[test]
fn the_files_are_listed_without_the_page_of_the_interface() {
    let site = site(
        "<style>html { background: #00aa00 }</style><title>First</title>
<a download='notes.html' href='/file' style='position: fixed; inset: 0'></a>",
    );
    let desk = start(&site, &["--native"]);
    desk.click_on_page(1);
    wait_until("the file", || desk.has_received("notes.html"));
    wait_until("the end of the file", || {
        files(&desk).iter().all(|file| file["state"] == "done")
    });
    let number = files(&desk)[0]["id"].clone();
    let button = |action: &str| format!("UseDownload({number}, {action})");

    desk.click_on_part("Downloads");
    wait_until("the list", || is_open(&desk));
    assert!(has_part(&desk, &button("Reveal")));
    // A click elsewhere only closes it: the button does not open it again.
    desk.click_on_part("Downloads");
    assert!(!is_open(&desk));
    // It keeps the keyboard until then.
    desk.key("ctrl+j");
    wait_until("the list again", || is_open(&desk));
    desk.key("Escape");
    assert!(!is_open(&desk));
    // The page takes it back with a click, which here saves the file once more.
    desk.key("ctrl+j");
    wait_until("the list for the third time", || is_open(&desk));
    desk.click_on_page(1);
    wait_until("the second file", || files(&desk).len() == 2);
    assert!(!is_open(&desk));

    desk.click_on_part("Downloads");
    wait_until("the list of two files", || is_open(&desk));
    desk.click_on_part(&button("Forget"));
    wait_until("a line less", || files(&desk).len() == 1);
    assert!(is_open(&desk));
    // With the keyboard, the first button empties the list.
    desk.key("Tab");
    desk.key("Return");
    wait_until("nothing in the list", || files(&desk).is_empty());
    assert!(is_open(&desk));
    assert_eq!(desk.received().len(), 2, "the files stay in their folder");
    assert_eq!(views(&desk), 1, "only the page");
}

/// It comes by itself when nobody is typing, as in the other interface. The page chose this moment: a click that is on its
/// way keeps nothing.
#[test]
fn a_program_that_waits_is_kept_or_deleted_from_the_list() {
    let site = site(
        "<style>html { background: #00aa00 }</style><title>First</title>
<a download='tool.sh' href='/file' style='position: fixed; inset: 0'></a>",
    );
    let desk = start(&site, &["--native"]);
    let button = |action: &str| {
        let number = files(&desk)[0]["id"].clone();
        format!("UseDownload({number}, {action})")
    };
    let is_read = || files(&desk)[0]["inspection"]["state"] == "done";
    desk.click_on_page(1);
    wait_until("the list", || is_open(&desk));
    wait_until("the end of the reading", is_read);
    assert_eq!(files(&desk)[0]["state"], "dangerous");
    // The mouse goes there and presses at once.
    let (x, y) = desk.middle_of(&button("Keep"));
    desk.click(x, y);
    desk.click(x, y);
    assert_eq!(files(&desk)[0]["state"], "dangerous");
    assert!(!desk.has_received("tool.sh"));
    thread::sleep(Duration::from_secs(2));
    desk.point(x - 20, y);
    desk.click(x, y);
    wait_until("the file", || desk.has_received("tool.sh"));
    wait_until("the end of the question", || {
        files(&desk)[0]["state"] == "done"
    });
    assert!(is_open(&desk));
    // What is known of it is still there, on demand.
    assert!(!has_part(&desk, &button("Look")));
    desk.click_on_part(&button("Details"));
    assert!(has_part(&desk, &button("Look")) && has_part(&desk, &button("CopyHash")));

    // The second one is deleted, with the keyboard.
    desk.key("Escape");
    assert!(!is_open(&desk));
    desk.click_on_page(1);
    wait_until("the second list", || {
        files(&desk).len() == 2 && is_open(&desk)
    });
    wait_until("the end of the second reading", is_read);
    let delete = button("Delete");
    let has_keyboard = |name: &str| {
        let parts = desk.ask(json!({ "ask": "parts" }));
        let mut parts = parts.as_array().into_iter().flatten();
        parts.any(|part| part["id"] == name && part["hasKeyboard"] == true)
    };
    for _ in 0..12 {
        if has_keyboard(&delete) {
            break;
        }
        desk.key("Tab");
    }
    assert!(has_keyboard(&delete));
    desk.key("Return");
    wait_until("the end of the file", || {
        files(&desk)[0]["state"] == "deleted"
    });
    assert_eq!(desk.received(), ["tool.sh"]);
    assert_eq!(views(&desk), 1, "only the page");
}

/// The end of a word would answer in the list, or be lost.
#[test]
fn a_program_that_waits_does_not_interrupt_what_is_typed() {
    let link = "<style>html { background: #00aa00 }</style><title>First</title>
<a download='tool.sh' href='/file' style='position: fixed; inset: 0'></a>";
    let site = Site::start(&[("/", Answer::Page(link)), ("/file", Answer::HeldFile)]);
    let desk = start(&site, &["--native"]);
    desk.click_on_page(1);
    // It is not in the list before its first bytes.
    wait_until("the request of the file", || site.count("/file") == 1);
    desk.key("ctrl+l");
    desk.write("a long wo");
    site.mend(true);
    wait_until("the end of the file", || {
        let files = files(&desk);
        files
            .first()
            .is_some_and(|file| file["state"] == "dangerous")
    });
    desk.write("rd");
    assert!(!is_open(&desk));
    assert!(has_part(&desk, "Address"));
    // The button says it, and shows it.
    desk.key("Escape");
    desk.click_on_part("Downloads");
    wait_until("the list", || is_open(&desk));
    assert_eq!(files(&desk)[0]["state"], "dangerous");
    assert_eq!(views(&desk), 1, "only the page");
}

/// Closing the window would lose what is still on its way, and nothing else than the bars can say it.
#[test]
fn a_window_that_still_receives_a_file_asks_before_it_closes() {
    let site = Site::start(&[
        (
            "/",
            Answer::Page(
                "<style>html { background: #00aa00 }</style><title>First</title>
<a download='notes.txt' href='/file' style='position: fixed; inset: 0'></a>",
            ),
        ),
        ("/file", Answer::SlowFile),
    ]);
    let desk = start(&site, &["--native"]);
    let is_asked = || has_part(&desk, "Question");
    desk.click_on_page(1);
    wait_until("the file", || {
        files(&desk).iter().any(|file| file["state"] == "running")
    });
    desk.click_on_part("Close");
    wait_until("the question", is_asked);
    assert_eq!(views(&desk), 1, "only the page");
    // It has the keyboard, and the window stays.
    desk.key("Escape");
    wait_until("the end of the question", || !is_asked());
    assert_eq!(files(&desk)[0]["state"], "running");
    desk.click_on_part("Close");
    wait_until("the question again", is_asked);
    desk.click_on_part("Agree");
    wait_until("the end of the window", || desk.windows() == 0);
}
