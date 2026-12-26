//! What is known of a file that can harm the computer, and what to do with it, is the same as in the web interface. See
//! `same_panels`, which runs both.

use serde_json::{Value, json};

use crate::{
    downloads::Action,
    file::{Button, Lower, Sheet},
    same_panels::{BOTH, button, compare, text},
    scene::Id,
    texts::Texts,
};

/// What is known of a file, and what to do with it. `use_part` gives what a button asks.
pub fn known(
    file: u32,
    sheet: &Sheet,
    texts: Texts,
    mut use_part: impl FnMut(Action) -> Vec<Value>,
) -> Vec<Value> {
    let mut all = Vec::new();
    for fact in &sheet.facts {
        all.push(json!({ "fact": fact.name, "value": fact.text, "isBad": fact.is_bad }));
        if fact.can_copy {
            let name = Action::CopyHash.name(texts);
            assert_eq!(
                use_part(Action::CopyHash),
                [json!({ "cmd": "analysis", "action": "copy-hash", "id": file })]
            );
            all.push(button(&name, vec![json!({ "copied": fact.text })]));
        }
    }
    let first = sheet.first();
    let mut press = |press: &Button| {
        let mut shown = json!({
            "button": press.said, "isShownAs": press.name, "isMain": press.is_primary,
        });
        if press.is_enabled {
            shown["gives"] = Id::UseDownload(file, press.action).gives().into();
            shown["isFirst"] = (first == Some(press.action)).into();
            let mut asks = use_part(press.action);
            if asks.first().is_some_and(|ask| ask["panel"] == "section") {
                let section = &asks[0]["data"]["section"];
                asks = vec![
                    json!({ "cmd": "run", "action": "settings" }),
                    json!({ "section": section }),
                ];
            }
            shown["asks"] = asks.into();
        } else {
            shown["isDisabled"] = true.into();
        }
        shown
    };
    if let Some(verdict) = &sheet.verdict {
        all.push(json!({ "stroke": verdict.mood }));
        all.push(text(&verdict.title));
        all.extend(verdict.others.iter().map(|line| text(line)));
        all.extend(verdict.links.iter().map(&mut press));
    }
    let buttons = match &sheet.lower {
        Lower::Choices(buttons) => buttons,
        Lower::Question {
            title,
            text: words,
            network,
            buttons,
        } => {
            all.extend((!title.is_empty()).then(|| text(title)));
            all.push(text(words));
            all.extend(network.as_ref().map(|network| {
                json!({
                    "switch": network.name, "detail": network.detail, "isOn": network.is_on,
                    "isDisabled": !network.is_enabled,
                })
            }));
            buttons
        }
    };
    all.extend(buttons.iter().chain(&sheet.decision).map(press));
    all
}

const REASONS: [&str; 7] = [
    "offline",
    "key",
    "quota",
    "minute",
    "day",
    "changed",
    "unexpected",
];

fn analyses() -> Vec<Value> {
    let mut all = vec![Value::Null];
    for state in ["asking", "sending", "sent", "unfinished"] {
        all.push(json!({ "state": state }));
    }
    for can_send in BOTH {
        all.push(json!({ "state": "unknown", "canSend": can_send }));
    }
    for reason in REASONS {
        all.push(json!({ "state": "failed", "reason": reason }));
    }
    let dates = [
        Value::Null,
        json!(1_700_000_000),
        json!(1_767_225_599),
        json!(1_709_208_000),
    ];
    for (flagged, date) in [0, 1, 2, 62].into_iter().zip(dates) {
        for engines in [70, 1234] {
            all.push(json!({
                "state": "report", "flagged": flagged, "engines": engines, "date": date, "localDate": date,
            }));
        }
    }
    all
}

fn inspections() -> Vec<Value> {
    let mut all = vec![
        Value::Null,
        json!({ "state": "running" }),
        json!({ "state": "failed" }),
    ];
    for signature in [
        json!({ "state": "absent" }),
        json!({ "state": "valid", "signer": "Éditeur & fils" }),
        json!({ "state": "untrusted", "signer": "Somebody" }),
        json!({ "state": "untrusted", "signer": null }),
        json!({ "state": "broken" }),
        json!({ "state": "unknown" }),
    ] {
        all.push(json!({ "state": "done", "sha256": "0123456789abcdef".repeat(4), "signature": signature }));
    }
    all
}

fn file(state: &str, inspection: &Value) -> Value {
    json!({
        "id": 1, "name": "a tool.exe", "host": "sea.test", "state": state, "received": 1_572_864, "total": 1_572_864,
        "canHarm": true, "isEndKnown": true, "canResume": false, "canRetry": true, "isMoving": false,
        "analysis": null, "inspection": inspection,
    })
}

#[test]
#[ignore = "needs Node: cargo test -p brume-native -- --include-ignored"]
fn what_is_known_of_a_file_is_the_same() {
    let mut cases = Vec::new();
    for state in ["dangerous", "done"] {
        for inspection in inspections() {
            // VirusTotal is only asked about a file that was read.
            let is_read = inspection["state"] == "done";
            for analysis in (analyses().into_iter()).filter(|it| is_read || it.is_null()) {
                for flags in 0..8_u32 {
                    let has = |rank: u32| flags & 1 << rank != 0;
                    let mut file = file(state, &inspection);
                    file["analysis"] = analysis.clone();
                    file["isMoving"] = has(0).into();
                    if has(0) {
                        file["host"] = Value::Null;
                    }
                    let state = json!({
                        "downloads": [file], "sandbox": "ready", "analysis": { "hasKey": true, "isOn": has(1) },
                    });
                    let sharing = if has(2) { json!(1) } else { Value::Null };
                    cases.push((
                        state,
                        json!({ "file": 1, "sandbox": null, "sharing": sharing }),
                    ));
                }
            }
        }
    }
    compare("file", cases);
}

#[test]
#[ignore = "needs Node: cargo test -p brume-native -- --include-ignored"]
fn the_question_of_the_sandbox_is_the_same() {
    let mut cases = Vec::new();
    for state in ["dangerous", "done"] {
        for inspection in inspections() {
            for sandbox in ["ready", "busy", "missing"] {
                for flags in 0..8_u32 {
                    let has = |rank: u32| flags & 1 << rank != 0;
                    let state = json!({
                        "downloads": [file(state, &inspection)], "sandbox": sandbox,
                        "analysis": { "hasKey": false, "isOn": false }, "settings": { "mullvad": has(0) },
                    });
                    let sharing = if has(2) { json!(1) } else { Value::Null };
                    let open = json!({ "id": 1, "network": has(1) });
                    cases.push((
                        state,
                        json!({ "file": 1, "sandbox": open, "sharing": sharing }),
                    ));
                }
            }
        }
    }
    compare("sandbox", cases);
}
