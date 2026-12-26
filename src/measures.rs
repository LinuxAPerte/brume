//! Times of the parts of Brume that work the most, to compare two ways of building it. Not a test:
//! `BRUME_LISTS=<folder of filter lists> cargo test --release --bin brume -- --ignored measures --nocapture`.

use std::{env, fs, hint::black_box, path::PathBuf, time::Instant};

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use url::Url;

use crate::{
    platform::hash::sha256,
    privacy::{
        blocker,
        filters::{self, Cosmetics},
        https::HttpsRules,
        links,
        sealed::{Kind, Seal, Typed},
        site::site_of,
    },
    storage::sealed,
};

const ROUNDS: usize = 7;

/// Prints the time of each round, for one repetition, in microseconds.
fn measure<T>(name: &str, repetitions: u32, mut work: impl FnMut() -> T) {
    let rounds: Vec<_> = (0..ROUNDS)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..repetitions {
                black_box(work());
            }
            start.elapsed().as_secs_f64() * 1e6 / f64::from(repetitions)
        })
        .collect();
    let mut sorted = rounds.clone();
    sorted.sort_by(f64::total_cmp);
    let rounds: Vec<_> = rounds.iter().map(|time| format!("{time:.1}")).collect();
    println!("{name}\t{:.1}\t{}", sorted[ROUNDS / 2], rounds.join(" "));
}

/// Like the one that the interface receives when something changes, with this number of tabs.
fn state(tabs: usize) -> Value {
    let tab = |number: usize| {
        json!({
            "id": number, "kind": "page", "veiled": false, "title": format!("Page {number} « été »"),
            "url": format!("https://www.site-{number}.example/articles/{number}?page=2#part"), "icon": number,
            "loading": false, "playing": false, "muted": false, "sleep": "awake", "waiting": false,
            "problem": false, "bubble": false, "asking": false,
        })
    };
    json!({ "list": (0..tabs).map(tab).collect::<Vec<_>>(), "active": 1, "canReopen": true })
}

#[test]
#[ignore = "these are measures"]
fn measures() {
    let folder = PathBuf::from(env::var_os("BRUME_LISTS").expect("the folder of the lists"));
    let entries = fs::read_dir(folder).unwrap();
    let mut files: Vec<_> = entries.map(|entry| entry.unwrap().path()).collect();
    files.sort();
    let lists: Vec<_> = files
        .iter()
        .map(|file| fs::read_to_string(file).unwrap())
        .collect();

    measure("lists: rules", 1, || {
        filters::compile(&lists).for_extension()
    });
    measure("lists: hidden elements", 1, || Cosmetics::new(&lists));
    let own = env::temp_dir().join(format!("brume-measures-{}", std::process::id()));
    fs::create_dir_all(own.join("lists")).unwrap();
    for (file, list) in files.iter().zip(&lists) {
        fs::write(own.join("lists").join(file.file_name().unwrap()), list).unwrap();
    }
    blocker::prepare(&own).unwrap();
    measure("lists: kept since the last start", 1, || {
        blocker::prepare(&own).unwrap()
    });
    let text = lists.concat();
    measure("fingerprint of the lists", 5, || {
        sha256(text.as_bytes()).unwrap()
    });

    let cosmetics = Cosmetics::new(&lists);
    let classes: Vec<_> = (0..200).map(|number| format!("class-{number}")).collect();
    measure("frame: what to hide", 20, || {
        cosmetics.css_for("https://www.lemonde.fr/article", &classes, &classes[..20])
    });
    let link = "https://www.shop.example/p/123?utm_source=x&id=5&gclid=abc&color=red";
    let rules = HttpsRules {
        enabled: true,
        ..Default::default()
    };
    measure("request: address", 5000, || {
        let url = Url::parse(link).unwrap();
        (links::clean(&url), rules.check(&url, false), site_of(&url))
    });
    let typed = [
        (Kind::Email, "zoe.martin@example.org"),
        (Kind::Password, "lamp-4821-river"),
    ];
    let typed = typed.map(|(kind, text)| Typed {
        kind,
        text: text.into(),
        at: 0,
    });
    measure("request: forms of what was typed", 50, || {
        Seal::new(&typed).is_some()
    });
    let seal = Seal::new(&typed).unwrap();
    let body = state(40).to_string();
    measure("request: search in 12 KB", 50, || {
        seal.find(link, body.as_bytes())
    });
    let wrapped = BASE64_STANDARD.encode(&body);
    measure("request: search in 12 KB of base64", 50, || {
        seal.find(link, wrapped.as_bytes())
    });

    let former = state(50);
    measure("state: 50 tabs, made, compared, written", 200, || {
        let state = state(50);
        (state != former, state.to_string())
    });
    let vault: Vec<_> = (0..500)
        .map(|number| state(1)["list"][0].to_string() + &number.to_string())
        .collect();
    let file = own.join("vault.bin");
    if sealed::write(&file, "measures", &vault).is_ok() {
        measure("vault: 500 entries written", 5, || {
            sealed::write(&file, "measures", &vault).unwrap()
        });
        measure("vault: 500 entries read", 5, || {
            sealed::read::<Vec<String>>(&file, "measures").unwrap()
        });
    }
    fs::remove_dir_all(own).unwrap();
}
