//! The menus say and ask the same things as those of the web interface, which `native/tests/same_menus.mjs` runs in Node.

use serde_json::{Value, json};

use crate::{
    menu::{Line, MenuKind, lines},
    node,
    state::State,
    texts::Texts,
};

const BOTH: [bool; 2] = [false, true];

/// Both systems and both languages for each case.
fn everywhere(cases: Vec<(Value, Value)>) -> Vec<(Value, Value)> {
    let mut all = Vec::new();
    for system in ["windows", "linux"] {
        for language in ["french", "english"] {
            all.extend(cases.iter().cloned().map(|(mut state, menu)| {
                state["settings"] =
                    json!({ "system": system, "language": language, "cellSize": "normal" });
                (state, menu)
            }));
        }
    }
    all
}

fn web(cases: &[(Value, Value)]) -> Vec<Vec<Value>> {
    let named = cases.iter();
    let named = named.map(|(state, menu)| json!({ "state": state, "menu": menu }));
    node::run("same_menus.mjs", named.collect())
}

/// The style of the web interface shows several spaces, and the ends of lines, as one space.
fn shown(text: &str) -> String {
    text.split([' ', '\n', '\t'])
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn native(state: &Value, menu: &Value) -> Vec<Value> {
    let mut known = State::default();
    for (part, value) in state.as_object().unwrap() {
        known.set(part, value.clone()).unwrap();
    }
    let id = |name: &str| menu[name].as_u64().unwrap() as u32;
    let kind = match menu["name"].as_str().unwrap() {
        "main" => MenuKind::Main,
        "tab-menu" => MenuKind::Tab(id("tab")),
        "bookmark-menu" => MenuKind::Bookmark(id("bookmark")),
        _ => MenuKind::Page,
    };
    let settings = &state["settings"];
    let texts = Texts {
        is_french: settings["language"] == "french",
        is_linux: settings["system"] == "linux",
    };
    let run = |action: &str| json!([{ "cmd": "run", "action": action }]);
    let line = |line: Line| match line {
        Line::Rule => json!({ "kind": "rule" }),
        Line::Zoom {
            percent,
            is_disabled,
        } => json!({
            "kind": "zoom",
            "label": texts.percent(percent),
            "isDisabled": is_disabled,
            "asked": [run("zoom-out"), run("zoom-reset"), run("zoom-in")],
        }),
        Line::Item(item) => json!({
            "kind": "item",
            "label": shown(&item.label),
            "keys": item.keys,
            "isDisabled": item.is_disabled,
            "asked": [item.command],
        }),
    };
    lines(&known, kind, texts).into_iter().map(line).collect()
}

/// What is written in another way, but does the same.
fn agreed(mut line: Value, state: &Value) -> Value {
    if let Some(label) = line["label"].as_str() {
        line["label"] = shown(label).into();
    }
    // An action that cannot be used asks nothing.
    if line["isDisabled"] == true {
        line["asked"] = Value::Null;
        return line;
    }
    let Some(asked) = line["asked"].get_mut(0).and_then(Value::as_object_mut) else {
        return line;
    };
    // An empty detail of a panel is the same as none.
    if asked.get("data").is_some_and(|data| *data == json!({})) {
        asked.remove("data");
    }
    // Brume copies the link itself, without what follows the user.
    if asked["cmd"] == "copy" {
        let menu = &state["menu"];
        let clean = &menu["cleanLink"];
        let link = if clean.is_null() {
            &menu["target"]["link"]
        } else {
            clean
        };
        assert_eq!(&asked["text"], link);
        line["asked"][0] = json!({ "cmd": "copy-from-menu" });
    }
    line
}

fn compare(cases: Vec<(Value, Value)>) {
    let cases = everywhere(cases);
    let expected = web(&cases);
    assert_eq!(expected.len(), cases.len());
    let mut wrong = 0;
    for ((state, menu), expected) in cases.iter().zip(expected) {
        let agree = |lines: Vec<Value>| -> Vec<Value> {
            let agree = |line| agreed(line, state);
            lines.into_iter().map(agree).collect()
        };
        let (expected, drawn) = (agree(expected), agree(native(state, menu)));
        if expected != drawn {
            wrong += 1;
            if wrong <= 3 {
                let text = |lines: &[Value]| -> String {
                    lines.iter().map(|line| format!("  {line}\n")).collect()
                };
                eprintln!(
                    "{state} {menu}\nweb:\n{}drawn:\n{}",
                    text(&expected),
                    text(&drawn)
                );
            }
        }
    }
    assert_eq!(wrong, 0, "different menus out of {}", cases.len());
}

#[test]
#[ignore = "needs Node: cargo test -p brume-native -- --include-ignored"]
fn the_main_menu_is_the_same() {
    let mut pages = vec![
        Value::Null,
        json!({ "kind": "new-tab" }),
        json!({ "kind": "settings" }),
    ];
    for is_painted in BOTH {
        for has_problem in BOTH {
            for is_bookmarked in BOTH {
                for zoom in [30, 67, 100, 110, 500] {
                    let problem = has_problem.then(|| json!({ "kind": "load", "error": "x" }));
                    pages.push(json!({
                        "kind": "page", "url": "https://sea.test/", "painted": is_painted, "zoom": zoom,
                        "problem": problem, "bookmark": is_bookmarked.then_some(4),
                    }));
                }
            }
        }
    }
    let mut cases = Vec::new();
    for page in pages {
        for can_reopen in BOTH {
            let tabs = json!({ "list": [], "active": null, "canReopen": can_reopen, "groups": [], "pins": [] });
            cases.push((
                json!({ "page": page, "tabs": tabs }),
                json!({ "name": "main" }),
            ));
        }
    }
    compare(cases);
}

#[test]
#[ignore = "needs Node: cargo test -p brume-native -- --include-ignored"]
fn the_menu_of_a_tab_is_the_same() {
    let mut cases = Vec::new();
    for kind in ["new-tab", "page", "settings"] {
        for is_muted in BOTH {
            for can_reopen in BOTH {
                for others in 0..3 {
                    let mut list = vec![json!({ "id": 7, "kind": kind, "muted": is_muted })];
                    list.extend((0..others).map(|id| json!({ "id": id, "kind": "page" })));
                    let tabs = json!({ "list": list, "active": 7, "canReopen": can_reopen, "groups": [], "pins": [] });
                    let menu = |id: u32| json!({ "name": "tab-menu", "tab": id, "x": 1, "y": 1 });
                    cases.push((json!({ "tabs": tabs }), menu(7)));
                    // It was closed meanwhile.
                    cases.push((json!({ "tabs": tabs }), menu(99)));
                }
            }
        }
    }
    compare(cases);
}

#[test]
#[ignore = "needs Node: cargo test -p brume-native -- --include-ignored"]
fn the_menu_of_a_bookmark_is_the_same() {
    let bookmark = |id: u32, folder: &str| json!({ "id": id, "title": "A", "url": format!("https://{id}.test/"), "folder": folder });
    let bookmarks = json!([
        bookmark(1, ""),
        bookmark(2, "Sea"),
        bookmark(3, ""),
        bookmark(4, "Sea"),
        bookmark(5, "Alone"),
        bookmark(6, ""),
    ]);
    let cases = (1..=7).map(|id| {
        let menu = json!({ "name": "bookmark-menu", "bookmark": id, "x": 1, "y": 1 });
        (json!({ "bookmarks": bookmarks }), menu)
    });
    compare(cases.collect());
}

#[test]
#[ignore = "needs Node: cargo test -p brume-native -- --include-ignored"]
fn the_menu_of_a_page_is_the_same() {
    // The commands of both engines, and one that Brume does not know.
    let names = [
        "back",
        "forward",
        "reload",
        "saveAs",
        "print",
        "undo",
        "redo",
        "cut",
        "copy",
        "paste",
        "selectAll",
        "saveLinkAs",
        "copyLinkLocation",
        "copyImage",
        "copyImageLocation",
        "saveImageAs",
        "saveMediaAs",
        "copyLinkToMedia",
        "pictureInPicture",
        "inspectElement",
        "unknown",
    ];
    let known = |is_enabled: fn(usize) -> bool| {
        let known = names.iter().enumerate().map(
            |(index, name)| json!({ "name": name, "command": index + 50, "enabled": is_enabled(index) }),
        );
        Value::Array(known.collect())
    };
    let items = [json!([]), known(|_| true), known(|index| index % 2 == 0)];
    let words = [
        Value::Null,
        json!(""),
        json!("   "),
        json!("mer"),
        json!(" two  words\nand a line "),
        json!("exactly twenty-four char"),
        json!("a selection that is much longer than the menu"),
    ];
    let link = json!("https://sea.test/?utm_source=x&a=1");
    let mut cases = Vec::new();
    for words in &words {
        for is_editable in BOTH {
            for (has_link, opens_link, is_cleaned) in [
                (false, false, false),
                (true, false, false),
                (true, true, false),
                (true, true, true),
            ] {
                for (has_image, opens_image) in [(false, false), (true, false), (true, true)] {
                    for items in &items {
                        let menu = json!({
                            "target": {
                                "x": 10, "y": 20, "link": has_link.then_some(&link),
                                "image": has_image.then_some("https://sea.test/a.png"),
                                "selection": words, "editable": is_editable,
                            },
                            "cleanLink": is_cleaned.then_some("https://sea.test/?a=1"),
                            "opensLink": opens_link, "opensImage": opens_image, "inPage": true, "items": items,
                        });
                        cases.push((json!({ "menu": menu }), json!({ "name": "page" })));
                    }
                }
            }
        }
    }
    compare(cases);
}
