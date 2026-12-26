//! The panel of the Mullvad mode shows and asks the same things as the one of the web interface, which
//! `native/tests/same_mullvad.mjs` runs in Node.

use serde_json::{Value, json};

use crate::{
    interface::Interface,
    mullvad::{Probing, Step, steps},
    node,
    scene::Id,
    theme::Theme,
};

fn open(case: &Value) -> Interface {
    let is_french = case["settings"]["language"] == "french";
    let mut interface = Interface::new((1280, 900), 1.0, Theme::Light, is_french);
    for part in ["settings", "proxy"] {
        interface.receive(part, case[part].clone()).unwrap();
    }
    interface.view.probing = match case["probing"].as_str() {
        Some("checking") => Some(Probing::Checking),
        Some("failed") => Some(Probing::Failed),
        _ => None,
    };
    interface.toggle_mullvad();
    interface.arrange();
    interface.take_requests();
    interface
}

/// What was asked, and what is known of the proxy after it.
fn done(interface: &mut Interface) -> Value {
    let probing = interface.view.probing.map(|probing| match probing {
        Probing::Checking => "checking",
        Probing::Failed => "failed",
    });
    json!({ "asks": interface.take_requests(), "probing": probing })
}

fn with(mut value: Value, more: Value) -> Value {
    let more = more.as_object().unwrap().clone();
    value.as_object_mut().unwrap().extend(more);
    value
}

fn drawn(case: &Value) -> Vec<Value> {
    let interface = open(case);
    let texts = interface.texts();
    let used = |step: Step| {
        let mut interface = open(case);
        assert!(interface.use_part(|part| part.id == Id::MullvadStep(step)));
        done(&mut interface)
    };
    let button = |step: Step, name: &str| {
        let part = interface.part(Id::MullvadStep(step)).unwrap();
        assert_eq!(part.name, texts.get(name));
        with(
            json!({ "button": part.name, "isPrimary": step == Step::Probe }),
            used(step),
        )
    };
    let switch = interface.part(Id::MullvadStep(Step::Switch)).unwrap();
    let (title, detail) = (texts.get("mullvad.title"), texts.get("mullvad.detail"));
    assert_eq!(switch.name, format!("{title}. {detail}"));
    let mut all = vec![
        json!({ "text": title }),
        json!({ "text": detail }),
        with(json!({ "isOn": switch.is_selected }), used(Step::Switch)),
    ];
    if let Some(said) = interface.part(Id::MullvadText) {
        all.push(json!({ "text": said.name }));
    }
    for step in steps(&interface.state, interface.view.probing) {
        match step {
            Step::Switch => {}
            Step::Anyway => all.push(button(step, "mullvad.anyway")),
            Step::Probe | Step::Check => all.push(button(step, "retry")),
        }
    }
    for reachable in [true, false] {
        let mut interface = open(case);
        interface.answered(&json!({ "type": "probe", "reachable": reachable }));
        all.push(done(&mut interface));
    }
    all
}

#[test]
#[ignore = "needs Node: cargo test -p brume-native -- --include-ignored"]
fn the_panel_of_the_mullvad_mode_is_the_same() {
    let mut cases = Vec::new();
    for language in ["french", "english"] {
        for system in ["windows", "linux"] {
            for host in ["10.64.0.1", "proxy.a-much-longer-name.example.test"] {
                for is_on in [false, true] {
                    for proxy in ["off", "checking", "connected", "unreachable"] {
                        for probing in [Value::Null, json!("checking"), json!("failed")] {
                            cases.push(json!({
                                "settings": {
                                    "language": language, "system": system, "mullvad": is_on,
                                    "proxyHost": host, "proxyPort": 1080,
                                },
                                "proxy": proxy, "probing": probing,
                            }));
                        }
                    }
                }
            }
        }
    }
    let expected: Vec<Vec<Value>> = node::run("same_mullvad.mjs", cases.clone());
    println!("{} panels of the Mullvad mode", cases.len());
    for (case, expected) in cases.iter().zip(expected) {
        assert_eq!(drawn(case), expected, "drawn, then web: {case}");
    }
}
