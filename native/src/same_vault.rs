//! The panel of the saved passwords shows and asks the same things as the one of the web interface, which
//! `native/tests/same_vault.mjs` runs in Node.

use serde_json::{Value, json};

use crate::{
    art::icons, interface::Interface, menu::MenuKey, node, same_panels::icon, scene::Id,
    state::State, theme::Theme, vault,
};

fn open(case: &Value) -> Interface {
    let is_french = case["settings"]["language"] == "french";
    let mut interface = Interface::new((1280, 900), 1.0, Theme::Light, is_french);
    interface
        .receive("window", json!({ "focused": true }))
        .unwrap();
    for (part, value) in case.as_object().unwrap() {
        interface.receive(part, value.clone()).unwrap();
    }
    interface.toggle_accounts();
    interface.arrange();
    interface.drawn(true);
    interface.set_time(60_000);
    interface.take_requests();
    interface
}

fn drawn(case: &Value) -> Vec<Value> {
    let interface = open(case);
    let has_button = interface.part(Id::Logins).is_some();
    let is_open = interface.part(Id::AccountsFrame).is_some();
    assert_eq!(has_button, is_open, "{case}");
    if !is_open {
        return Vec::new();
    }
    let texts = interface.texts();
    let mut state = State::default();
    for (part, value) in case.as_object().unwrap() {
        state.set(part, value.clone()).unwrap();
    }
    let mut all = vec![
        json!({ "text": texts.get("vault.title") }),
        json!({ "text": texts.get("vault.fill-detail") }),
    ];
    for (rank, login) in vault::accounts(&state).enumerate() {
        let id = Id::Account(login.id);
        let name = &interface.part(id).unwrap().name;
        // With the keyboard, then as a screen reader does.
        let mut with_keys = open(case);
        (0..=rank).for_each(|_| assert!(with_keys.key(MenuKey::Next)));
        with_keys.arrange();
        with_keys.key(MenuKey::Enter);
        let mut with_reader = open(case);
        assert!(with_reader.use_part(|part| part.id == id));
        let asks = with_keys.take_requests();
        assert_eq!(asks, with_reader.take_requests());
        with_keys.arrange();
        let is_open = with_keys.part(Id::AccountsFrame).is_some();
        all.push(icon(&icons::KEY));
        all.push(json!({ "account": name, "waits": id.gives(), "asks": asks, "isOpen": is_open }));
    }
    all
}

fn vaults() -> Vec<Value> {
    let login = |id: u32, origin: &str, username: &str| json!({ "id": id, "origin": origin, "username": username });
    let long = "somebody.with.a.very.long.name.that.does.not.fit@mail.sea.test";
    vec![
        json!([]),
        json!([login(1, "https://sea.test", "ada")]),
        json!([login(7, "https://sea.test", "")]),
        json!([
            login(3, "https://sea.test", long),
            login(2, "https://sea.test", "Élodie ⚓")
        ]),
        // Other sites, although they look like this one.
        json!([
            login(1, "http://sea.test", "a"),
            login(2, "https://sea.test:81", "b"),
            login(3, "https://www.sea.test", "c"),
            login(4, "https://sea.test.pub.test", "d"),
        ]),
        json!([
            login(1, "https://pub.test", "a"),
            login(5, "https://sea.test", "b"),
            login(6, "https://www.sea.test", "c"),
            login(8, "https://sea.test", "d"),
        ]),
    ]
}

fn pages() -> Vec<Value> {
    let page = |kind: &str, url: &str, origin: Value, problem: Value| json!({ "tab": 3, "kind": kind, "url": url, "origin": origin, "problem": problem });
    let sea = json!("https://sea.test");
    let load = json!({ "kind": "load", "error": "certificate" });
    vec![
        page("page", "https://sea.test/a?b#c", sea.clone(), Value::Null),
        page("page", "https://sea.test:443/", sea.clone(), Value::Null),
        page("page", "https://sea.test/a", sea.clone(), load),
        page("new-tab", "", Value::Null, Value::Null),
        page(
            "page",
            "https://sea.test:81/",
            json!("https://sea.test:81"),
            Value::Null,
        ),
        page(
            "page",
            "http://sea.test/",
            json!("http://sea.test"),
            Value::Null,
        ),
        page(
            "page",
            "https://www.sea.test/",
            json!("https://www.sea.test"),
            Value::Null,
        ),
        page(
            "page",
            "https://other.test/",
            json!("https://other.test"),
            Value::Null,
        ),
    ]
}

#[test]
#[ignore = "needs Node: cargo test -p brume-native -- --include-ignored"]
fn the_panel_of_the_passwords_is_the_same() {
    let mut cases = Vec::new();
    for system in ["windows", "linux"] {
        for language in ["french", "english"] {
            for logins in vaults() {
                for page in pages() {
                    cases.push(json!({
                        "page": page, "vault": { "logins": logins },
                        "settings": { "system": system, "language": language },
                    }));
                }
            }
        }
    }
    let expected: Vec<Vec<Value>> = node::run("same_vault.mjs", cases.clone());
    let count = expected.iter().filter(|panel| !panel.is_empty()).count();
    println!("{} pages, {count} panels", cases.len());
    assert!(count > 20, "only {count} panels");
    for (case, expected) in cases.iter().zip(expected) {
        assert_eq!(drawn(case), expected, "drawn, then web: {case}");
    }
}
