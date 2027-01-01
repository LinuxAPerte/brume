//! The panel of the site shows and asks the same things as the one of the web interface, which `native/tests/same_site.mjs`
//! runs in Node.

use serde_json::{Value, json};

use crate::{interface::Interface, node, same_panels::icon, scene::Id, site, theme::Theme};

const BOTH: [bool; 2] = [false, true];

fn drawn(case: &Value) -> Vec<Value> {
    let is_french = case["settings"]["language"] == "french";
    let mut interface = Interface::new((1280, 2000), 1.0, Theme::Light, is_french);
    for (part, value) in case.as_object().unwrap() {
        interface.receive(part, value.clone()).unwrap();
    }
    interface.toggle_site();
    interface.use_site(Id::ShowHosts);
    interface.arrange();
    interface.take_requests();
    let texts = interface.texts();
    let mut use_part = |id: Id| {
        // It is really on the screen.
        assert!(interface.use_part(|part| part.id == id), "no {id}");
        interface.take_requests()
    };
    let state: crate::state::State = {
        let mut state = crate::state::State::default();
        for (part, value) in case.as_object().unwrap() {
            state.set(part, value.clone()).unwrap();
        }
        state
    };
    let page = state.page.as_ref().unwrap();
    let text = |text: String| json!({ "text": text });
    let (symbol, title, detail) = site::connection(page);
    let mut all = vec![
        json!({ "isDocked": true }),
        text(
            page.site
                .clone()
                .unwrap_or_else(|| "127.0.0.1:81".to_owned()),
        ),
        icon(symbol),
        text(texts.get(title)),
        text(texts.get(detail)),
    ];
    for line in site::lines(&state, texts) {
        let id = Id::Choice(line.choice);
        all.push(json!({
            "switch": line.name, "detail": line.detail, "isOn": line.is_on, "isEnabled": line.is_enabled,
            "asks": use_part(id),
        }));
        let hosts = site::hosts(&state);
        if line.choice != site::Choice::Blocker || hosts.is_empty() {
            continue;
        }
        all.push(json!({ "button": texts.get("blocker.details"), "asks": [] }));
        for (name, count) in hosts {
            all.push(json!({ "host": name, "count": count.to_string() }));
        }
    }
    let permissions = site::permissions(&state);
    if !permissions.is_empty() {
        all.push(text(texts.get("site.permissions")));
    }
    for (rank, (name, is_allowed)) in permissions.into_iter().enumerate() {
        let shown = texts.get(&format!("permission.{name}"));
        all.push(icon(site::permission_icon(name)));
        all.push(text(shown.clone()));
        all.push(json!({
            "switch": shown, "detail": "", "isOn": is_allowed, "isEnabled": true,
            "asks": use_part(Id::Permission(rank)),
        }));
        let asks = use_part(Id::ForgetPermission(rank));
        all.push(json!({ "button": texts.get("site.forget"), "asks": asks }));
    }
    all
}

fn pages() -> Vec<Value> {
    let page = |site: Value, connection: &str| {
        json!({
            "tab": 3, "kind": "page", "site": site, "url": "http://127.0.0.1:81/a", "origin": "http://127.0.0.1:81",
            "connection": connection, "problem": null, "blocked": 0, "blockedHosts": [], "blockerOff": false,
            "turbo": false, "kept": false, "veiled": false, "httpAllowed": false, "permissions": null,
        })
    };
    let mut pages = Vec::new();
    for site in [json!("sea.test"), Value::Null] {
        for connection in ["secure", "insecure", "none", "local"] {
            pages.push(page(site.clone(), connection));
        }
    }
    let known = page(json!("sea.test"), "secure");
    for flags in 0..32_u32 {
        let has = |rank: u32| flags & 1 << rank != 0;
        let mut page = known.clone();
        page["blockerOff"] = has(0).into();
        page["turbo"] = has(1).into();
        page["kept"] = has(2).into();
        page["veiled"] = has(3).into();
        page["httpAllowed"] = has(4).into();
        pages.push(page);
    }
    for (count, hosts) in [
        (1, json!([["spy.test", 1]])),
        (
            1234,
            json!([["a.test", 2], ["b.test", 1230], ["c.test", 2]]),
        ),
    ] {
        let mut page = known.clone();
        page["blocked"] = count.into();
        page["blockedHosts"] = hosts;
        pages.push(page);
    }
    for permissions in [
        json!({}),
        json!({ "camera": true }),
        json!({
            "camera": false, "microphone": true, "location": false, "notifications": true, "clipboard": false,
            "downloads": true,
        }),
    ] {
        for site in [json!("sea.test"), Value::Null] {
            let mut page = page(site, "secure");
            page["permissions"] = permissions.clone();
            pages.push(page);
        }
    }
    let mut broken = known;
    broken["problem"] = json!({ "kind": "load", "error": "certificate" });
    pages.push(broken);
    pages
}

#[test]
#[ignore = "needs Node: cargo test -p brume-native -- --include-ignored"]
fn the_panel_of_the_site_is_the_same() {
    let mut cases = Vec::new();
    // Only Linux can lack a safe place for the key.
    for (system, can_keep) in [("windows", true), ("linux", true), ("linux", false)] {
        for language in ["french", "english"] {
            for (blocker, https_only) in BOTH.map(|on| BOTH.map(|other| (on, other))).concat() {
                for (page, forgets) in pages()
                    .into_iter()
                    .flat_map(|page| BOTH.map(|on| (page.clone(), on)))
                {
                    let settings = json!({
                        "system": system, "language": language, "blocker": blocker, "httpsOnly": https_only,
                        "forgetSites": forgets, "canKeep": can_keep,
                    });
                    cases.push(json!({ "page": page, "settings": settings }));
                }
            }
        }
    }
    let expected: Vec<Vec<Value>> = node::run("same_site.mjs", cases.clone());
    let mut wrong = 0;
    for (case, expected) in cases.iter().zip(expected) {
        let shown = drawn(case);
        if shown != expected {
            wrong += 1;
            if wrong <= 3 {
                eprintln!("{case}");
                for (side, items) in [("web", &expected), ("drawn", &shown)] {
                    eprintln!("{side}:");
                    items.iter().for_each(|item| eprintln!("  {item}"));
                }
            }
        }
    }
    println!("{} panels of a site", cases.len());
    assert_eq!(wrong, 0, "different panels out of {}", cases.len());
}
