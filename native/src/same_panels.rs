//! The questions, the notices and the list of the downloads show and ask the same things as those of the web interface, which
//! `native/tests/same_panels.mjs` runs in Node.

use std::fs;

use serde_json::{Value, json};

use crate::{
    art::Icon,
    downloads,
    file::{self, Open, Sheet},
    interface::Interface,
    list::List,
    menu::MenuKey,
    node::{self, UI},
    notices::{self, Notice},
    question::sheet,
    same_files,
    scene::Id,
    theme::Theme,
};

pub const BOTH: [bool; 2] = [false, true];

/// A state, what the interface knows besides, and what is looked at.
struct Case {
    state: Value,
    view: Value,
    what: &'static str,
}

fn web(cases: &[Case]) -> Vec<Vec<Value>> {
    let named = cases
        .iter()
        .map(|case| json!({ "state": case.state, "view": case.view, "what": case.what }));
    node::run("same_panels.mjs", named.collect())
}

/// The shapes of an icon, as `ui/icons/index.js` writes them.
pub fn icon(icon: &Icon) -> Value {
    let outline = |rows: &[u16]| {
        let mut path = String::new();
        for (y, &row) in rows.iter().enumerate() {
            let mut x = 0;
            while x < 16 {
                let length = (row >> x).trailing_ones();
                if length > 0 {
                    path.push_str(&format!("M{x} {y}h{length}v1h-{length}z"));
                }
                x += length + 1;
            }
        }
        path
    };
    json!({ "icon": [outline(&icon.soft), outline(&icon.full)] })
}

pub fn text(text: &str) -> Value {
    json!({ "text": text })
}

pub fn button(name: &str, asks: Vec<Value>) -> Value {
    json!({ "button": name, "gives": false, "isMain": false, "isFirst": false, "asks": asks })
}

fn drawn(case: &Case) -> Vec<Value> {
    let is_french = case.state["settings"]["language"] == "french";
    let mut interface = Interface::new((1280, 700), 1.0, Theme::Light, is_french);
    for (part, value) in case.state.as_object().unwrap() {
        interface.receive(part, value.clone()).unwrap();
    }
    if let Some(toast) = case.view.get("toast") {
        interface.show_toast(toast);
    }
    interface.arrange();
    interface.take_requests();
    match case.what {
        "question" => question(interface, &case.view),
        "downloads" | "file" | "sandbox" => list(interface, &case.view),
        _ => notices(interface),
    }
}

fn question(mut interface: Interface, view: &Value) -> Vec<Value> {
    if view["isSilenced"] == true || view["rememberAnswer"].is_number() {
        interface.answer_question(Id::Remember);
    }
    let asking = interface.view.asking.as_ref().expect("a question");
    let (sheet, current, is_checked) = (
        sheet(&asking.question, interface.texts()),
        asking.current,
        asking.is_checked,
    );
    let mut all = Vec::new();
    all.extend((!sheet.title.is_empty()).then(|| text(&sheet.title)));
    all.extend((!sheet.fault.is_empty()).then(|| text(&sheet.fault)));
    all.extend(sheet.icon.map(icon));
    let texts = [&sheet.text, &sheet.written, &sheet.warning].into_iter();
    all.extend(texts.filter(|text| !text.is_empty()).map(|line| text(line)));
    for field in &sheet.fields {
        all.push(json!({
            "field": field.name, "value": asking.text_of(field.id), "isSecret": field.id == Id::Password,
            "isFirst": current == Some(field.id),
        }));
    }
    for (field, written) in sheet
        .fields
        .iter()
        .zip(view["written"].as_array().into_iter().flatten())
    {
        interface.answer_question(field.id);
        interface.question_typed(written.as_str().unwrap());
    }
    all.extend(
        sheet
            .check
            .map(|name| json!({ "check": name, "isChecked": is_checked })),
    );
    for choice in &sheet.choices {
        interface.answer_question(choice.id);
        all.push(json!({
            "button": choice.name, "gives": choice.id.gives(), "isMain": choice.is_primary,
            "isFirst": current == Some(choice.id), "asks": interface.take_requests(),
        }));
    }
    interface.key(MenuKey::Close);
    all.push(json!({ "closing": interface.take_requests() }));
    all
}

fn notices(mut interface: Interface) -> Vec<Value> {
    let texts = interface.texts();
    let mut shown: Vec<Notice> = notices::of_page(&interface.state, texts);
    let toast = interface.view.toast.as_ref();
    shown.extend(toast.map(|toast| notices::toast(toast, texts)));
    let mut all = Vec::new();
    for notice in shown {
        all.push(icon(notice.icon));
        all.push(text(format!("{} {}", notice.text, notice.more).trim_end()));
        let close = (notice.close, texts.get("close"));
        for (id, name) in notice.button.into_iter().chain([close]) {
            interface.answer_notice(id);
            let mut button = button(&name, interface.take_requests());
            button["gives"] = id.gives().into();
            all.push(button);
        }
    }
    all
}

fn list(mut interface: Interface, view: &Value) -> Vec<Value> {
    let texts = interface.texts();
    let files = interface.state.downloads.clone();
    let id = |value: &Value| value.as_u64().map(|id| id as u32);
    let network = view["sandbox"]["network"] == true;
    let open = Open {
        details: id(&view["file"]),
        sandbox: id(&view["sandbox"]["id"]).map(|file| (file, network)),
        sharing: id(&view["sharing"]),
    };
    let sheets: Vec<Option<Sheet>> = files
        .iter()
        .map(|item| {
            let is_shown = file::is_shown(item, open);
            is_shown.then(|| file::sheet(item, open, &interface.state, texts))
        })
        .collect();
    let mut use_part = |id: Id| {
        // Each button is used from what was shown first.
        let mut list = List::default();
        list.open = open;
        interface.view.list = Some(list);
        interface.use_list(id);
        interface.take_requests()
    };
    let mut all = vec![text(&texts.get("download.title"))];
    if downloads::can_forget_all(&files) {
        let name = texts.get("download.forget-all");
        all.push(button(&name, use_part(Id::ForgetDownloads)));
    }
    if files.is_empty() {
        all.push(text(&texts.get("download.empty")));
    }
    for (file, sheet) in files.iter().zip(&sheets) {
        let row = downloads::row(file, texts);
        all.push(icon(row.icon));
        all.push(text(file.name.as_deref().unwrap()));
        all.push(text(&row.detail));
        all.extend(
            row.main
                .map(|action| button(&action.name(texts), use_part(Id::Download(file.id)))),
        );
        for action in row.controls {
            let asks = use_part(Id::UseDownload(file.id, action));
            all.push(button(&action.name(texts), asks));
        }
        if let Some(sheet) = sheet {
            let use_part = |action| use_part(Id::UseDownload(file.id, action));
            all.extend(same_files::known(file.id, sheet, texts, use_part));
        }
        all.extend(row.progress.map(|done| {
            let done = done.map(|done| (done * 100.0).round().to_string());
            json!({ "progress": done })
        }));
    }
    all.push(json!({ "closing": [] }));
    all
}

/// The style of the web interface shows several spaces, and the ends of lines, as one space.
fn one_line(mut item: Value) -> Value {
    if let Some(text) = item["text"].as_str() {
        let words = text.split([' ', '\n', '\t']);
        let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
        item["text"] = words.join(" ").into();
    }
    item
}

/// Both systems and both languages for each case.
pub fn compare(what: &'static str, cases: Vec<(Value, Value)>) {
    let mut all = Vec::new();
    for system in ["windows", "linux"] {
        for language in ["french", "english"] {
            // Only Linux leaves a signature unread.
            let is_known = |(state, _): &&(Value, Value)| {
                state["downloads"][0]["inspection"]["signature"]["state"] != "unknown"
            };
            let cases = cases
                .iter()
                .filter(|case| system == "linux" || is_known(case));
            all.extend(cases.map(|(state, view)| {
                let mut state = state.clone();
                state["settings"]["system"] = system.into();
                state["settings"]["language"] = language.into();
                state["window"] = json!({ "focused": true });
                let view = view.clone();
                Case { state, view, what }
            }));
        }
    }
    let expected = web(&all);
    assert_eq!(expected.len(), all.len());
    let mut wrong = 0;
    for (case, expected) in all.iter().zip(expected) {
        let expected: Vec<Value> = expected.into_iter().map(one_line).collect();
        let shown: Vec<Value> = drawn(case).into_iter().map(one_line).collect();
        if expected != shown {
            wrong += 1;
            if wrong <= 3 {
                eprintln!("{} {}", case.state, case.view);
                for (side, items) in [("web", &expected), ("drawn", &shown)] {
                    eprintln!("{side}:");
                    items.iter().for_each(|item| eprintln!("  {item}"));
                }
            }
        }
    }
    println!("{} cases of {what}", all.len());
    assert_eq!(wrong, 0, "different {what} out of {}", all.len());
}

const SITES: [&str; 5] = [
    "https://a.test",
    "http://a.test",
    "https://long.name.of.a.site.test:8443",
    "http://127.0.0.1:81",
    "https://[::1]",
];

#[test]
#[ignore = "needs Node: cargo test -p brume-native -- --include-ignored"]
fn the_questions_are_the_same() {
    let mut cases = Vec::new();
    for site in SITES {
        for permission in [
            "camera",
            "microphone",
            "location",
            "notifications",
            "clipboard",
            "downloads",
        ] {
            let question =
                json!({ "kind": "permission", "id": 7, "origin": site, "permission": permission });
            for kept in [Value::Null, json!(7)] {
                cases.push((
                    json!({ "question": question }),
                    json!({ "rememberAnswer": kept }),
                ));
            }
        }
        for origin in [json!(site), Value::Null] {
            for dialog in ["alert", "confirm", "leave", "resend"] {
                for message in ["", "Effacer ?", "One  line.\nAnother one.\n"] {
                    for (can_silence, is_silenced) in [(false, false), (true, false), (true, true)]
                    {
                        if ["leave", "resend"].contains(&dialog)
                            && (can_silence || !message.is_empty())
                        {
                            continue;
                        }
                        let question = json!({
                            "kind": "dialog", "id": 3, "dialog": dialog, "origin": origin, "message": message, "text": "",
                            "canSilence": can_silence,
                        });
                        cases.push((
                            json!({ "question": question }),
                            json!({ "isSilenced": is_silenced }),
                        ));
                    }
                }
            }
            for application in [json!("Courrier"), Value::Null] {
                for without_proxy in BOTH {
                    let question = json!({
                        "kind": "outside", "id": 4, "origin": origin, "application": application,
                        "address": "mailto:a@b.test?subject=x%20y", "withoutProxy": without_proxy,
                    });
                    cases.push((json!({ "question": question }), json!({})));
                }
            }
        }
    }
    for site in SITES {
        for message in ["", "Your  name?"] {
            for text in ["", "Marie", " two  words "] {
                for written in [Value::Null, json!([""]), json!(["Ève \"x\" "])] {
                    for (can_silence, is_silenced) in [(false, false), (true, false), (true, true)]
                    {
                        let question = json!({
                            "kind": "dialog", "id": 3, "dialog": "prompt", "origin": site, "message": message, "text": text,
                            "canSilence": can_silence,
                        });
                        let view = json!({ "isSilenced": is_silenced, "written": written });
                        cases.push((json!({ "question": question }), view));
                    }
                }
            }
        }
        for is_exposed in BOTH {
            for refused in BOTH {
                for written in [["", ""], ["a", ""], ["", "b"], ["Ève", " c\"d "]] {
                    let question = json!({
                        "kind": "sign-in", "id": 9, "origin": site, "isExposed": is_exposed, "refused": refused,
                    });
                    cases.push((
                        json!({ "question": question }),
                        json!({ "written": written }),
                    ));
                }
            }
        }
    }
    for count in [1, 2, 1500] {
        let question = json!({ "kind": "leaving", "count": count });
        cases.push((json!({ "question": question }), json!({})));
    }
    compare("question", cases);
}

#[test]
#[ignore = "needs Node: cargo test -p brume-native -- --include-ignored"]
fn the_notices_are_the_same() {
    let mut cases = Vec::new();
    let page = |sealed: Value, blocked: Value| {
        json!({ "page": {
            "kind": "page", "url": "https://a.test/", "sealed": sealed, "blockedWindow": blocked,
        } })
    };
    let sealed =
        |host: &str, kind: &str, count: u32| json!({ "host": host, "kind": kind, "count": count });
    let (one, two) = (
        sealed("spy.test", "email", 1),
        sealed("other.test:81", "password", 3),
    );
    for sealed in [
        json!([]),
        json!([one]),
        json!([two]),
        json!([two, one]),
        json!([one, two, one]),
    ] {
        for blocked in [
            Value::Null,
            json!("https://b.test/x"),
            json!("http://[::1]:81/"),
            json!("about:blank"),
            json!("data:text/html,https://bank.test"),
            json!("file:///etc/hostname"),
        ] {
            cases.push((page(sealed.clone(), blocked), json!({ "toast": null })));
        }
    }
    // Every short message that has a text, with a number and without one.
    for file in ["en.js", "en-data.js"] {
        let texts = fs::read_to_string(format!("{UI}/texts/{file}")).unwrap();
        for line in texts.lines() {
            let Some(rest) = line.trim_start().strip_prefix("\"toast.") else {
                continue;
            };
            let code = rest.split('"').next().unwrap();
            for count in [Value::Null, json!(1), json!(1234)] {
                if line.contains('[') == count.is_null() || code == "download-started" {
                    continue;
                }
                let toast = json!({ "toast": { "code": code, "count": count } });
                cases.push((page(json!([]), Value::Null), toast));
            }
        }
    }
    assert!(cases.len() > 60, "only {} texts", cases.len() - 25);
    compare("notice", cases);
}

#[test]
#[ignore = "needs Node: cargo test -p brume-native -- --include-ignored"]
fn the_downloads_are_the_same() {
    let mut cases = vec![(json!({ "downloads": [] }), json!({}))];
    let sizes: [f64; 9] = [
        0.0,
        1.0,
        999.0,
        1000.0,
        10_239.0,
        1_572_864.0,
        52_428_800.0,
        3_300_000_000.0,
        9.9e15,
    ];
    for state in [
        "running",
        "paused",
        "done",
        "failed",
        "disk-error",
        "deleted",
        "held",
        "dangerous",
    ] {
        for received in sizes {
            for total in [Value::Null, json!(0), json!(received * 3.0 + 1.0)] {
                for flags in 0..16_u32 {
                    let has = |rank: u32| flags & 1 << rank != 0;
                    let file = json!({
                        "id": 4, "name": "a file.pdf", "host": "sea.test", "state": state, "received": received,
                        "total": total, "canHarm": has(0), "isEndKnown": has(1), "canResume": has(2),
                        "canRetry": has(3), "isMoving": has(1), "analysis": null,
                        "inspection": { "state": if has(0) { "failed" } else { "running" } },
                    });
                    cases.push((json!({ "downloads": [file] }), json!({})));
                }
            }
        }
    }
    compare("downloads", cases);
}
