//! Checks the rules produced from short filters, and the decisions they lead to.

use serde_json::{Value, json};

use super::*;

fn compiled(lines: &str) -> (Vec<Value>, Stats) {
    let compiled = compile(&[lines.to_owned()]);
    let rules = serde_json::from_str(&compiled.for_extension()).unwrap();
    (rules, compiled.stats)
}

/// The only rule made from `lines`, without its number.
fn rule(lines: &str) -> Value {
    let (mut rules, _) = compiled(lines);
    assert_eq!(rules.len(), 1, "{lines}: {rules:#?}");
    rules[0].as_object_mut().unwrap().remove("id");
    rules.remove(0)
}

fn block(condition: Value) -> Value {
    json!({ "priority": 3, "action": { "type": "block" }, "condition": condition })
}

fn allow(condition: Value) -> Value {
    json!({ "priority": 4, "action": { "type": "allow" }, "condition": condition })
}

#[test]
fn converts_patterns() {
    for (line, condition) in [
        (
            "||Ads.example^",
            json!({ "requestDomains": ["ads.example"] }),
        ),
        ("/banner/*", json!({ "urlFilter": "/banner/" })),
        ("*-ad-", json!({ "urlFilter": "-ad-" })),
        ("|https://ads.", json!({ "urlFilter": "|https://ads." })),
        ("||*.ads.example^", json!({ "urlFilter": ".ads.example^" })),
        (
            "||a.example/é",
            json!({ "urlFilter": "||a.example/%C3%A9" }),
        ),
        (
            "||bücher.example^",
            json!({ "requestDomains": ["xn--bcher-kva.example"] }),
        ),
        (
            "||bücher.example/x",
            json!({ "urlFilter": "||xn--bcher-kva.example/x" }),
        ),
        (r"/ads\d+\.js/", json!({ "regexFilter": r"ads\d+\.js" })),
        (
            "/Ad/x$match-case",
            json!({ "urlFilter": "/Ad/x", "isUrlFilterCaseSensitive": true }),
        ),
        (
            "||a.example^ # note",
            json!({ "requestDomains": ["a.example"] }),
        ),
    ] {
        assert_eq!(rule(line), block(condition), "{line}");
    }
}

#[test]
fn converts_options() {
    for (options, condition) in [
        (
            "script,xhr",
            json!({ "resourceTypes": ["script", "xmlhttprequest"] }),
        ),
        (
            "beacon,frame,css",
            json!({ "resourceTypes": ["sub_frame", "stylesheet", "ping"] }),
        ),
        ("popup,script", json!({ "resourceTypes": ["script"] })),
        (
            "~image",
            json!({ "excludedResourceTypes": ["main_frame", "image"] }),
        ),
        ("3p", json!({ "domainType": "thirdParty" })),
        ("~third-party", json!({ "domainType": "firstParty" })),
        ("first-party", json!({ "domainType": "firstParty" })),
        (
            "domain=a.example|~b.a.example",
            json!({ "initiatorDomains": ["a.example"], "excludedInitiatorDomains": ["b.a.example"] }),
        ),
        (
            "to=a.example|~b.a.example",
            json!({ "requestDomains": ["a.example"], "excludedRequestDomains": ["b.a.example"] }),
        ),
        (
            "from=a.example,denyallow=b.example|c.example",
            json!({
                "initiatorDomains": ["a.example"],
                "excludedRequestDomains": ["b.example", "c.example"]
            }),
        ),
        (
            "method=POST|get",
            json!({ "requestMethods": ["get", "post"] }),
        ),
        ("method=~get", json!({ "excludedRequestMethods": ["get"] })),
        (
            "redirect=noop.js,script",
            json!({ "resourceTypes": ["script"] }),
        ),
        ("___,reason=ads", json!({})),
    ] {
        let mut condition = condition;
        condition["urlFilter"] = json!("/ad/x");
        assert_eq!(
            rule(&format!("/ad/x${options}")),
            block(condition),
            "{options}"
        );
    }
}

#[test]
fn skips_what_cannot_be_expressed() {
    for line in [
        "||a.example^$popup",
        "||a.example^$redirect-rule=noop.js",
        "||a.example^$csp=default-src 'none'",
        "||a.example^$unknown",
        "||a.example^$removeparam=/^utm/",
        "||a.example^$ghide",
        "||a.example^$~document,script,~script",
        "||a.example^$domain=/ads/",
        "||a.example^$domain=~/ads/",
        "||a.example^$domain=",
        "||a.example^$method=brew",
        "@@||a.example^$redirect=noop.js",
        "@@||a.example^$cname",
        "@@||a.example^$popup",
        r"/ads(?=x)/",
        "a b",
        "*",
        "|https://",
        "||^$third-party",
        "*$document",
        "@@*",
    ] {
        let (rules, stats) = compiled(line);
        assert!(rules.is_empty(), "{line}: {rules:?}");
        assert_eq!((stats.network_filters, stats.skipped), (1, 1), "{line}");
    }
}

#[test]
fn ignores_other_lines() {
    let lines = "[Adblock Plus 2.0]\n! Comment\n# Comment\n##.ad\na.example#@#.ad\n\
                 a.example#$#body { x: y }\n@@||a.example^$generichide\n@@||a.example^$ehide,domain=b\n\
                 127.0.0.1 localhost\n::1 ip6-localhost\n0.0.0.0 0.0.0.0";
    let (rules, stats) = compiled(lines);
    assert!(rules.is_empty(), "{rules:?}");
    assert_eq!(stats, Stats::default());
}

#[test]
fn merges_hosts() {
    let (rules, stats) = compiled(
        "||b.example^\n||a.example^\n||a.example^\n0.0.0.0 c.example d.example # note\n\
         ||e.example^$3p\n||f.example^$third-party",
    );
    assert_eq!(rules.len(), 2);
    let all = json!({ "requestDomains": ["a.example", "b.example", "c.example", "d.example"] });
    let third_party =
        json!({ "requestDomains": ["e.example", "f.example"], "domainType": "thirdParty" });
    assert!(rules.iter().any(|rule| rule["condition"] == all));
    assert!(rules.iter().any(|rule| rule["condition"] == third_party));
    let expected = Stats {
        network_filters: 7,
        rules: 2,
        blocking_rules: 2,
        blocked_hosts: 4,
        skipped: 0,
    };
    assert_eq!(stats, expected);
}

#[test]
fn keeps_the_host_when_the_destination_is_limited() {
    assert_eq!(
        rule("||cdn.example^$to=b.cdn.example"),
        block(json!({ "urlFilter": "||cdn.example^", "requestDomains": ["b.cdn.example"] }))
    );
}

#[test]
fn orders_priorities() {
    let priority = |line: &str| rule(line)["priority"].as_u64().unwrap();
    let ordered = [
        "||a.example^$removeparam=x",
        "@@||a.example^$removeparam",
        "||a.example^",
        "@@||a.example^",
        "||a.example^$important",
        "@@||a.example^$important",
    ];
    assert!(ordered.iter().map(|line| priority(line)).eq(1..=6));
}

#[test]
fn numbers_blocking_rules_first() {
    let (rules, stats) = compiled(
        "@@||a.example^\n||b.example^$removeparam=x\n/ad/x\n@@||c.example^$document\n\
         /ad/y$important\n||d.example^",
    );
    assert!(
        rules
            .iter()
            .map(|rule| rule["id"].as_u64().unwrap())
            .eq(1..=6)
    );
    assert_eq!((stats.rules, stats.blocking_rules), (6, 3));
    for rule in &rules {
        let is_first = rule["id"].as_u64().unwrap() <= 3;
        assert_eq!(rule["action"]["type"] == "block", is_first, "{rule}");
    }
}

#[test]
fn only_blocks_pages_when_asked() {
    assert_eq!(
        rule("||a.example^$document"),
        block(json!({ "requestDomains": ["a.example"], "resourceTypes": ["main_frame"] }))
    );
    let all = rule("||a.example^$all");
    let types = all["condition"]["resourceTypes"].as_array().unwrap();
    assert!(types.contains(&json!("main_frame")) && types.contains(&json!("script")));
}

#[test]
fn applies_page_options_to_the_page_itself() {
    let (rules, _) = compiled("/gate.php$document,script,domain=a.example");
    let conditions: Vec<_> = rules.iter().map(|rule| &rule["condition"]).collect();
    assert_eq!(
        conditions,
        [
            &json!({
                "urlFilter": "/gate.php",
                "requestDomains": ["a.example"],
                "resourceTypes": ["main_frame"]
            }),
            &json!({
                "urlFilter": "/gate.php",
                "initiatorDomains": ["a.example"],
                "resourceTypes": ["script"]
            }),
        ]
    );
    // A page is never a third party of itself.
    let condition = &rule("||a.example^$document,script,3p")["condition"];
    assert_eq!(condition["resourceTypes"], json!(["script"]));
}

#[test]
fn converts_exceptions() {
    assert_eq!(
        rule("@@||a.example^"),
        allow(json!({ "requestDomains": ["a.example"] }))
    );
    assert_eq!(
        rule("@@||a.example^$ghide,script"),
        allow(json!({ "requestDomains": ["a.example"], "resourceTypes": ["script"] }))
    );
    let (rules, _) = compiled("@@||a.example^$document,script");
    let found: Vec<_> = rules
        .iter()
        .map(|rule| (&rule["action"]["type"], &rule["condition"]["resourceTypes"]))
        .collect();
    assert_eq!(
        found,
        [
            (&json!("allow"), &json!(["script"])),
            (
                &json!("allowAllRequests"),
                &json!(["main_frame", "sub_frame"])
            ),
        ]
    );
}

#[test]
fn cancels_filters() {
    let (rules, stats) = compiled(
        "||a.example^$script,third-party,domain=x.example|y.example\n||b.example^\n/c$popup,script\n\
         ||a.example^$badfilter,from=y.example|x.example,3p,script\n/c$script,badfilter",
    );
    assert_eq!(rules.len(), 2, "{rules:#?}");
    assert_eq!((stats.network_filters, stats.skipped), (5, 0));
    // Also across lists, whatever their order.
    let lists = [
        "||a.example^$badfilter".to_owned(),
        "||a.example^".to_owned(),
    ];
    assert_eq!(compile(&lists).stats.rules, 0);
}

#[test]
fn removes_parameters() {
    let action = |names: Value| {
        json!({
            "type": "redirect",
            "redirect": { "transform": { "queryTransform": { "removeParams": names } } }
        })
    };
    let pages = json!(["main_frame", "sub_frame", "xmlhttprequest"]);
    let found = rule("||a.example^$removeparam=id");
    assert_eq!(found["action"], action(json!(["id"])));
    assert_eq!(
        found["condition"],
        json!({
            "urlFilter": "^id=",
            "isUrlFilterCaseSensitive": true,
            "requestDomains": ["a.example"],
            "resourceTypes": pages
        })
    );

    // One rule for each parameter, and each of them removes both.
    let (rules, _) = compiled("$removeparam=b\n$removeparam=a");
    let found: Vec<_> = rules
        .iter()
        .map(|rule| (&rule["condition"]["urlFilter"], &rule["action"]))
        .collect();
    let both = action(json!(["a", "b"]));
    assert_eq!(found, [(&json!("^a="), &both), (&json!("^b="), &both)]);

    let (rules, _) = compiled("||a.example/x^$removeparam=id");
    let found: Vec<_> = rules
        .iter()
        .map(|rule| &rule["condition"]["urlFilter"])
        .collect();
    assert_eq!(found, ["||a.example/x^*^id=", "||a.example/x^id="]);
}

#[test]
fn limits_regular_expressions() {
    let lines: String = (0..1005).map(|n| format!("/ad[0-9]{n}/\n")).collect();
    let (rules, stats) = compiled(&lines);
    assert_eq!((rules.len(), stats.skipped), (1000, 5));
}

/// One invalid rule would make the engine reject all of them.
#[test]
fn only_writes_valid_rules() {
    let patterns = [
        "||*||*x", "||*", "|", "||", "|||a", "||^", "||.^", "*|", "|*|", "||é^", "||é/é", "é", "$",
        "||a..b^", "||[::1]^", "^", "//", "||a b^", "@@", "@@||", "\u{1}x", "||xn--a^", "/\\/",
    ];
    let options = [
        "",
        "$domain=|",
        "$domain=é.example|A.example",
        "$to=x.*",
        "$~script,script",
        "$all,~doc",
        "$removeparam=é",
        "$removeparam=a",
        "$important,3p,1p",
        "$denyallow=a",
        "$script",
    ];
    for pattern in patterns {
        for option in options {
            let line = format!("{pattern}{option}");
            for rule in compiled(&line).0 {
                assert_valid(&rule, &line);
            }
        }
    }
}

fn assert_valid(rule: &Value, line: &str) {
    let condition = rule["condition"].as_object().unwrap();
    for (key, value) in condition {
        match value {
            Value::Array(items) => assert!(!items.is_empty(), "{line}: {key} is empty"),
            Value::String(text) => {
                assert!(
                    text.is_ascii() && !text.is_empty(),
                    "{line}: {key} is {text}"
                );
                assert!(!text.starts_with("||*"), "{line}: {text}");
            }
            _ => {}
        }
        if key.ends_with("omains") {
            for host in value.as_array().unwrap() {
                let host = host.as_str().unwrap();
                assert_eq!(domains::normalize(host).as_deref(), Some(host), "{line}");
            }
        }
    }
}
