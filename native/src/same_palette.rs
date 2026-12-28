//! The palette finds, shows and asks the same things as the one of the web interface, which
//! `native/tests/same_palette.mjs` runs in Node.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::{
    dates::DAY, interface::Interface, node, palette::groups, scene::Id, suggest::Sign,
    theme::Theme, typing::FieldKey,
};

fn open(case: &Value) -> Interface {
    let is_french = case["state"]["settings"]["language"] == "french";
    let mut interface = Interface::new((1280, 900), 1.0, Theme::Light, is_french);
    for (part, value) in case["state"].as_object().unwrap() {
        interface.receive(part, value.clone()).unwrap();
    }
    interface.arrange();
    interface.toggle_palette();
    interface.typed(case["text"].as_str().unwrap());
    interface.view.palette.as_mut().unwrap().current = case["current"].as_u64().unwrap() as usize;
    interface.arrange();
    interface.take_requests();
    interface
}

/// What Enter asks, with what is held. The keyboard first goes back to the page.
fn asked(case: &Value, index: usize, (control, alt): (bool, bool)) -> Vec<Value> {
    let mut interface = open(case);
    interface.view.palette.as_mut().unwrap().current = index;
    let enter = FieldKey::Enter {
        control,
        alt,
        shift: false,
    };
    assert!(interface.field_key(enter, ""));
    assert!(interface.view.palette.is_none());
    let mut asked = interface.take_requests();
    assert_eq!(asked.remove(0), json!({ "cmd": "focus-page" }));
    asked
}

fn drawn(case: &Value) -> Value {
    let interface = open(case);
    let palette = interface.view.palette.as_ref().unwrap();
    let mut index = 0;
    let mut shown = Vec::new();
    for group in groups(&interface.state, &palette.text, interface.texts()) {
        let mut lines = Vec::new();
        for found in group.found {
            let ways = [(false, false), (true, false), (false, true)];
            lines.push(json!({
                "icon": match found.sign {
                    Sign::Icon(icon) => json!(icon.symbol.path),
                    Sign::Tab(_) => json!("tab"),
                    Sign::Bookmark(_) => json!("bookmark"),
                    Sign::Closed(_) => json!("closed"),
                    Sign::Group(_) => json!("group"),
                },
                "title": found.title, "detail": found.detail, "hint": found.hint,
                "isCurrent": index == palette.current,
                "asks": ways.map(|held| asked(case, index, held)),
            }));
            // Drawn, unless it is out of sight.
            assert!(interface.part(Id::Result(index)).is_some());
            index += 1;
        }
        shown.push(json!({ "title": group.title, "lines": lines }));
    }
    let field = interface.field().unwrap();
    json!({ "name": field.name, "hint": field.hint, "text": field.text, "groups": shown })
}

#[test]
#[ignore = "needs Node: cargo test -p brume-native -- --include-ignored"]
fn the_palette_is_the_same() {
    let tab = |id: u32, kind: &str, title: &str, url: &str| {
        let group = [None, Some(1), Some(2), None, None][id as usize % 5];
        json!({
            "id": id, "kind": kind, "title": title, "url": url, "group": group, "pin": null,
            "sleep": if id == 2 { "closed" } else { "awake" },
        })
    };
    let many: Vec<Value> = (10..20)
        .map(|id| tab(id, "page", &format!("Page {id}"), "https://many.test/"))
        .collect();
    let few = vec![
        tab(1, "page", "Météo de Paris", "https://a.test/"),
        tab(2, "page", "Carte météo", "https://www.b.test/x"),
        tab(3, "new-tab", "", ""),
        tab(4, "settings", "", ""),
        tab(5, "page", "", "http://meteo.test/page"),
    ];
    let bookmarks = json!([
        { "id": 1, "title": "Le temps", "url": "https://meteo.example/", "folder": "" },
        { "id": 2, "title": "Météo marine", "url": "https://c.test/", "folder": "Mer" },
        { "id": 3, "title": "Recharger la batterie", "url": "https://www.d.test/r?x=1", "folder": "" },
    ]);
    let pages = [
        json!({ "kind": "new-tab" }),
        json!({ "kind": "page", "url": "https://a.test/", "painted": true, "bookmark": 1 }),
        json!({ "kind": "page", "url": "https://a.test/", "painted": false }),
        json!({ "kind": "page", "url": "https://a.test/", "painted": true, "problem": { "error": "offline" } }),
    ];
    let groups = json!([
        { "id": 1, "name": "Mer", "colour": 0, "isFolded": true },
        { "id": 2, "name": "", "colour": 5, "isFolded": false },
    ]);
    // Today, or before it.
    let today = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let today = today.as_secs() as i64 / DAY * DAY;
    let closed = |seconds: &[i64]| -> Vec<Value> {
        let closed = seconds.iter().enumerate();
        closed
            .map(|(id, &seconds)| {
                let title = ["Marées", "", "Une page"][id % 3];
                json!({
                    "id": 40 + id, "title": title, "url": format!("https://www.closed.test/tab/{id}"), "icon": null,
                    "closed": (today + seconds) * 1000, "localTime": today + seconds, "isToday": seconds >= 0,
                })
            })
            .collect()
    };
    let lately = [
        json!([]),
        json!(closed(&[5 * 3600 + 59, 0])),
        json!(closed(&[
            13 * 3600,
            60,
            -1,
            -3 * DAY,
            -40 * DAY,
            -400 * DAY
        ])),
    ];
    let texts = [
        "",
        "  ",
        "METEO",
        "mar mété",
        "tab",
        "re",
        "mode",
        "Ctrl",
        "https://a.test/",
        "zz <b>",
    ];
    // More of them than the palette shows.
    let lists = [(&few, &texts[..]), (&many, &["", "page"][..])];
    let mut cases = Vec::new();
    for (language, system) in [
        ("french", "windows"),
        ("french", "linux"),
        ("english", "windows"),
        ("english", "linux"),
    ] {
        for (rank, page) in pages.iter().enumerate() {
            for (tabs, texts) in lists {
                for text in texts {
                    let is_odd = rank % 2 == 1;
                    cases.push(json!({
                        "text": text, "current": rank % 3,
                        "state": {
                            "settings": {
                                "style": "simple", "language": language, "system": system, "blocker": is_odd,
                                "tabLayout": if is_odd { "vertical" } else { "horizontal" },
                            },
                            "page": page, "bookmarks": bookmarks,
                            "tabs": { "active": 1, "canReopen": is_odd, "list": tabs, "groups": groups, "pins": [], "closedToday": lately[rank % 3] },
                            "window": { "focused": true, "veil": if is_odd { json!("window") } else { Value::Null } },
                        },
                    }));
                }
            }
        }
    }
    let expected: Vec<Value> = node::run("same_palette.mjs", cases.clone());
    let lines = |answer: &Value| -> usize {
        let groups = answer["groups"].as_array().unwrap().iter();
        groups
            .map(|group| group["lines"].as_array().unwrap().len())
            .sum()
    };
    println!(
        "{} palettes, {} lines",
        cases.len(),
        expected.iter().map(lines).sum::<usize>()
    );
    for (case, mut expected) in cases.iter().zip(expected) {
        // The web interface keeps a choice that is past the end until the next key.
        if case["current"].as_u64().unwrap() as usize >= lines(&expected) {
            let last = expected["groups"]
                .as_array_mut()
                .unwrap()
                .last_mut()
                .unwrap();
            last["lines"].as_array_mut().unwrap().last_mut().unwrap()["isCurrent"] = json!(true);
        }
        assert_eq!(drawn(case), expected, "drawn, then web: {case}");
    }
}
