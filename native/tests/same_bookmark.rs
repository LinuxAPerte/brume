//! The form of a bookmark says and asks the same things as the one of the web interface, which
//! `native/tests/same_bookmark.mjs` runs in Node.

mod common;

use std::{
    io::Write,
    process::{Command, Stdio},
};

use brume_native::{Entry, FieldKey, Id, Role, Theme};
use common::Screen;
use serde_json::{Value, json};

/// Small: each case draws several windows.
const WIDTH: i32 = 880;
const FIELDS: [(Entry, &str); 3] = [
    (Entry::Title, "title"),
    (Entry::Address, "url"),
    (Entry::Folder, "folder"),
];

fn web(cases: &[Value]) -> Vec<Value> {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/same_bookmark.mjs");
    let mut node = Command::new("node")
        .args([script, concat!(env!("CARGO_MANIFEST_DIR"), "/../ui")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("this test needs Node");
    let mut input = node.stdin.take().unwrap();
    let asked = json!(cases).to_string();
    input.write_all(asked.as_bytes()).unwrap();
    drop(input);
    let answer = node.wait_with_output().unwrap();
    assert!(answer.status.success());
    serde_json::from_slice(&answer.stdout).unwrap()
}

fn open(case: &Value) -> Option<Screen> {
    let mut screen = Screen::new((f64::from(WIDTH), 440.0), 1.0, Theme::Light, json!({}));
    for (part, value) in case["state"].as_object().unwrap() {
        screen.change(part, value.clone());
    }
    let chosen = case["chosen"].as_u64().map(|id| id as u32);
    screen.interface.toggle_form(chosen);
    screen.interface.arrange();
    screen.interface.take_requests();
    screen.interface.part(Id::FormFrame)?;
    Some(screen)
}

/// The keyboard writes in each field, then the button is pressed.
fn press(case: &Value, button: Id) -> Value {
    let mut screen = open(case).unwrap();
    for (_, name) in FIELDS {
        if let Some(text) = case["written"][name].as_str() {
            screen.interface.typed(text);
        }
        screen.interface.field_key(FieldKey::Next, "");
        screen.interface.arrange();
    }
    let name = screen.interface.part(button).unwrap().name.clone();
    let mut asked = screen.click(button);
    asked.retain(|asked| asked["cmd"] != "focus-page");
    let is_open = screen.interface.part(Id::FormFrame).is_some();
    json!({ "name": name, "asked": asked, "isOpen": is_open })
}

fn native(case: &Value) -> Value {
    let Some(mut screen) = open(case) else {
        return Value::Null;
    };
    let title = screen.interface.part(Id::FormTitle).unwrap().name.clone();
    let frame = screen.area(Id::FormFrame);
    let mut fields = Vec::new();
    for (entry, _) in FIELDS {
        let field = screen.interface.field().unwrap();
        let part = screen.interface.part(Id::Entry(entry)).unwrap();
        assert_eq!(part.value, field.text);
        fields.push(json!({ "label": part.name, "value": field.text, "hint": field.hint }));
        screen.interface.field_key(FieldKey::Next, "");
        screen.interface.arrange();
    }
    let parts = screen.interface.parts();
    let buttons = parts.filter(|part| part.id.is_of_form() && part.role == Role::Button);
    let buttons: Vec<Id> = buttons
        .map(|part| part.id)
        .filter(|&id| id != Id::ShowFolders)
        .collect();
    if screen.interface.part(Id::ShowFolders).is_some() {
        screen.click(Id::ShowFolders);
    }
    let parts = screen.interface.parts();
    let folders = parts.filter(|part| matches!(part.id, Id::KnownFolder(_)));
    json!({
        "label": title,
        "title": title,
        "isCentred": (frame.left + frame.right - WIDTH).abs() <= 4,
        "fields": fields,
        "folders": folders.map(|part| part.name.clone()).collect::<Vec<_>>(),
        "buttons": buttons.into_iter().map(|id| press(case, id)).collect::<Vec<_>>(),
    })
}

fn cases() -> Vec<Value> {
    let bookmark = |id: u32, title: &str, folder: &str| json!({ "id": id, "title": title, "url": format!("https://{id}.test/?a#b"), "folder": folder });
    let kept = [
        json!([]),
        json!([bookmark(4, "Four", "")]),
        json!([
            bookmark(1, "One", "Sea"),
            bookmark(4, " Four é 🙂", "Sea/Wind"),
            bookmark(2, "", ""),
            bookmark(3, "Three", "Sea"),
            bookmark(9, "Nine", "work"),
        ]),
    ];
    let page = |title: &str, bookmark: Option<u32>| json!({ "kind": "page", "title": title, "url": "https://sea.test/a?b", "bookmark": bookmark });
    let pages = [
        page("The sea", None),
        page("", None),
        page("The sea", Some(4)),
        // It was removed meanwhile.
        page("The sea", Some(77)),
    ];
    let written = [
        json!({}),
        json!({ "title": "Mer", "url": "https://other.test/", "folder": "A / B" }),
        json!({ "title": "  ", "folder": "" }),
        json!({ "title": "" }),
        json!({ "url": "" }),
        json!({ "title": "", "url": "", "folder": "" }),
    ];
    let mut cases = Vec::new();
    for bookmarks in &kept {
        for written in &written {
            for language in ["french", "english"] {
                let settings = json!({ "language": language, "system": "windows" });
                let mut add = |page: &Value, chosen: Option<u32>| {
                    let state =
                        json!({ "bookmarks": bookmarks, "page": page, "settings": settings });
                    cases.push(json!({ "state": state, "chosen": chosen, "written": written }));
                };
                for page in &pages {
                    add(page, None);
                }
                for chosen in [1, 2, 4, 77] {
                    add(&json!({ "kind": "new-tab" }), Some(chosen));
                }
            }
        }
    }
    cases
}

#[test]
#[ignore = "needs Node: cargo test -p brume-native -- --include-ignored"]
fn the_form_is_the_same() {
    let cases = cases();
    let expected = web(&cases);
    assert_eq!(expected.len(), cases.len());
    let forms = expected.iter().filter(|form| !form.is_null()).count();
    assert!(forms > cases.len() / 2 && forms < cases.len());
    let mut wrong = 0;
    for (case, expected) in cases.iter().zip(expected) {
        let drawn = native(case);
        if drawn != expected {
            wrong += 1;
            if wrong <= 3 {
                eprintln!("{case}\nweb:   {expected}\ndrawn: {drawn}\n");
            }
        }
    }
    println!("{} forms compared", cases.len());
    assert_eq!(wrong, 0, "different forms out of {}", cases.len());
}
