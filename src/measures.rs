//! Times of the parts of Brume that work the most, and the memory that they ask for, to compare two ways of building it.
//! Not a test: `BRUME_LISTS=<folder of filter lists> cargo test --release --bin brume -- --ignored measures --nocapture`.
//! `BRUME_FAKE_SITES=<the list of the fake sites>` and `BRUME_EXTENSION=<a .crx>` add theirs.
//!
//! Each line gives the median time in microseconds, then for one repetition the number of times that memory was asked for,
//! the kilobytes taken at the worst moment, those that the result still holds, and the time of each round.

use std::{
    alloc::{GlobalAlloc, Layout, System},
    env, fs,
    hint::black_box,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::Instant,
};

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use url::Url;

#[cfg(windows)]
use crate::extensions::package;
use crate::{
    import::Visit,
    platform::hash::sha256,
    privacy::{
        blocker,
        filters::{self, Cosmetics},
        https::HttpsRules,
        links,
        phishing::Phishing,
        sealed::{Kind, Seal, Typed},
        site::site_of,
    },
    storage::{history::History, sealed},
};

const ROUNDS: usize = 7;

/// The memory of the system, counted. Unlike a time, it does not depend on what else the computer does.
struct Counted;

static TIMES: AtomicUsize = AtomicUsize::new(0);
static HELD: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

fn count(size: usize) {
    TIMES.fetch_add(1, Relaxed);
    MOST.fetch_max(HELD.fetch_add(size, Relaxed) + size, Relaxed);
}

#[global_allocator]
static MEMORY: Counted = Counted;

// SAFETY: everything is passed on to the memory of the system.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size());
        // SAFETY: the same promise as here.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count(layout.size());
        // SAFETY: the same promise as here.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, memory: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count(size);
        HELD.fetch_sub(layout.size(), Relaxed);
        // SAFETY: the same promise as here.
        unsafe { System.realloc(memory, layout, size) }
    }

    unsafe fn dealloc(&self, memory: *mut u8, layout: Layout) {
        HELD.fetch_sub(layout.size(), Relaxed);
        // SAFETY: the same promise as here.
        unsafe { System.dealloc(memory, layout) }
    }
}

/// Prints one line, see the top of this file.
fn measure<T>(name: &str, repetitions: u32, mut work: impl FnMut() -> T) {
    let (times, before) = (TIMES.load(Relaxed), HELD.load(Relaxed));
    MOST.store(before, Relaxed);
    let result = black_box(work());
    let times = TIMES.load(Relaxed) - times;
    let [most, held] = [&MOST, &HELD].map(|it| it.load(Relaxed).saturating_sub(before) / 1024);
    drop(result);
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
    println!(
        "{name}\t{:.1} us\t{times} times\t{most} KB at most\t{held} KB held\t{}",
        sorted[ROUNDS / 2],
        rounds.join(" ")
    );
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
    measure("lists: rules for Linux", 1, || {
        filters::compile(&lists).for_webkit()
    });
    measure("lists: hidden elements", 1, || Cosmetics::new(&lists));
    let own = env::temp_dir().join(format!("brume-measures-{}", std::process::id()));
    fs::create_dir_all(own.join("lists")).unwrap();
    for (file, list) in files.iter().zip(&lists) {
        fs::write(own.join("lists").join(file.file_name().unwrap()), list).unwrap();
    }
    if let Some(file) = env::var_os("BRUME_FAKE_SITES") {
        fs::copy(file, own.join("phishing.txt")).unwrap();
        measure("fake sites: read", 1, || Phishing::load(&own));
        let mut fake = Phishing::load(&own);
        fake.is_on = true;
        let urls = [
            "https://www.lemonde.fr/article/2026/12/30/a.html?x=1",
            "https://a.b.c.example.co.uk/",
        ];
        let urls = urls.map(|url| Url::parse(url).unwrap());
        measure("fake sites: two pages", 5000, || {
            urls.each_ref().map(|url| fake.stops(url))
        });
    }
    blocker::prepare(&own).unwrap();
    measure("lists: kept since the last start", 1, || {
        blocker::prepare(&own).unwrap()
    });
    measure("lists: names of the trackers", 1, || {
        blocker::tracker_hosts(&own)
    });
    let text = lists.concat();
    measure("fingerprint of the lists", 5, || {
        sha256(text.as_bytes()).unwrap()
    });

    let cosmetics = Cosmetics::new(&lists);
    let classes: Vec<_> = (0..200).map(|number| format!("class-{number}")).collect();
    measure("frame: what to hide", 20, || {
        let mut page = cosmetics.page("https://www.lemonde.fr/article");
        cosmetics.css_for(&mut page, &classes, &classes[..20])
    });
    // A page that grows: forty times, some of its new elements have a name of the lists.
    let names = ["ad-banner", "adsbox", "sponsored-post", "taboola"];
    measure("page that grows: what to hide", 1, || {
        let mut page = cosmetics.page("https://www.lemonde.fr/article");
        let parts = (0..40).map(|step: usize| {
            let classes = [format!("part-{step}"), names[step % names.len()].to_owned()];
            cosmetics.css_for(&mut page, &classes, &[])
        });
        parts.collect::<Vec<_>>()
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
    let visits = (0..20_000).map(|number| Visit {
        url: format!("https://www.site-{number}.example/articles/{number}?page=2"),
        title: format!(
            "Page {number}{}",
            if number % 2 == 0 { " « été »" } else { "" }
        ),
        count: number,
        last: number.into(),
    });
    let mut history = History::load(own.join("history.bin")).unwrap();
    // Linux has no safe place for the key: these pages only stay in the memory.
    let _ = history.add(1, visits.collect());
    measure("address bar: search in 20000 pages", 1, || {
        history.search("Site-199 été", 6).len()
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
    #[cfg(windows)]
    if let Some(file) = env::var_os("BRUME_EXTENSION") {
        measure("extension: read and checked", 1, || {
            package::from_file(fs::read(&file).unwrap()).ok().unwrap()
        });
        let package = package::from_file(fs::read(&file).unwrap()).ok().unwrap();
        let mut folders = (0..).map(|number| own.join(format!("extension-{number}")));
        measure("extension: written", 1, || {
            package.write(&folders.next().unwrap()).unwrap();
        });
    }
    fs::remove_dir_all(own).unwrap();
}
