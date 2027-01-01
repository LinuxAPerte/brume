//! What a page reaches beside the proxy of the Mullvad mode, and behind the back of the blocker.

use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    harness::profile::Profile,
    proxy::Proxy,
    server::{Answer::*, Site},
    ways::{self, Door, FILTER},
};

/// Time left to the slowest ways, such as a worker or a page prepared in advance.
const DELAY: Duration = Duration::from_secs(8);

#[test]
fn no_way_of_a_page_goes_around_the_proxy() {
    // `leaks` proves that the same page reaches these doors when nothing stops it.
    let (doors, site) = ways::open();
    let proxy = Proxy::start(&[
        ("127.0.0.1", site.address().port(), site.address()),
        ("localhost", site.address().port(), site.address()),
    ]);
    let mut settings = proxy.settings();
    settings["httpsOnly"] = json!(false);
    let profile = Profile::new("", settings);
    let browser = profile.start();
    browser.open(&site.url("/"));
    thread::sleep(DELAY);
    let visits = ways::visits(&doors);
    println!("asked to the proxy: {:?}", proxy.hosts());
    println!("BESIDE THE PROXY: {}", ways::names(&visits).join(", "));
    assert!(
        proxy.hosts().contains("tracker.localhost"),
        "the page tried nothing"
    );
    assert_eq!(ways::names(&visits), [""; 0]);
    browser.close();
}

/// Ways that the page of `ways` does not try. `at` gives the address of the tracker for each of them.
const OTHERS: &[(&str, &str)] = &[
    (
        "font",
        "new FontFace('f', `url(${at})`).load().catch(() => {})",
    ),
    (
        "video",
        "Object.assign(document.createElement('video'), { src: at, preload: 'auto' }).load()",
    ),
    ("audio", "new Audio(at).load()"),
    (
        "track",
        "{ const film = add('video'); film.src = '/film'; const track = document.createElement('track'); track.default = true; track.src = at; film.crossOrigin = 'anonymous'; film.append(track); track.track.mode = 'showing'; }",
    ),
    ("object", "add('object').data = at"),
    ("embed", "add('embed').src = at"),
    ("srcset", "add('img').srcset = `${at} 1x`"),
    (
        "picture-of-svg",
        "add('div').innerHTML = `<svg><image href='${at}'/></svg>`",
    ),
    (
        "shape-of-css",
        "add('div').style = `width:9px;height:9px;background:url(${at})`",
    ),
    (
        "cursor",
        "add('div').style = `width:9px;height:9px;border-image:url(${at}) 1`",
    ),
    (
        "sandboxed-frame",
        "{ const frame = add('iframe'); frame.sandbox = 'allow-scripts'; frame.srcdoc = `<script>fetch('${at}')<\\/script>`; }",
    ),
    (
        "blob-frame",
        "add('iframe').src = URL.createObjectURL(new Blob([`<script>new Image().src = '${at}'<\\/script>`], { type: 'text/html' }))",
    ),
    (
        "data-frame",
        "add('iframe').src = `data:text/html,<script>fetch('${at}',{mode:'no-cors'})<\\/script>`",
    ),
    (
        "nested-worker",
        "new Worker(code(`new Worker(URL.createObjectURL(new Blob([\"fetch('${at}')\"])))`))",
    ),
    (
        "imported-by-worker",
        "new Worker(code(`importScripts('${at}')`))",
    ),
    (
        "worklet",
        "new AudioContext().audioWorklet.addModule(at).catch(() => {})",
    ),
    (
        "form-in-frame",
        "{ add('iframe').name = 'hole'; const form = add('form'); form.target = 'hole'; form.method = 'post'; form.action = at; form.submit(); }",
    ),
    (
        "xhr",
        "{ const request = new XMLHttpRequest(); request.open('GET', at); request.send(); }",
    ),
    (
        "redirect",
        "fetch('/redirect', { mode: 'no-cors' }).catch(() => {})",
    ),
    ("redirected-image", "new Image().src = '/redirected-image'"),
    (
        "redirected-frame",
        "add('iframe').src = '/redirected-frame'",
    ),
    (
        "redirected-beacon",
        "navigator.sendBeacon('/redirected-beacon', 'x')",
    ),
    (
        "leaving-beacon",
        "addEventListener('pagehide', () => navigator.sendBeacon(at, 'x'))",
    ),
    (
        "leaving-fetch",
        "addEventListener('pagehide', () => fetch(at, { method: 'POST', mode: 'no-cors', keepalive: true, body: 'x' }))",
    ),
];

const REDIRECTED: &[&str] = &[
    "redirect",
    "redirected-image",
    "redirected-frame",
    "redirected-beacon",
];

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// The names of the ways that led to the tracker.
fn reached_with(filter: &str) -> Vec<String> {
    let doors: Vec<_> = OTHERS.iter().map(|(name, _)| Door::open(name)).collect();
    let mut page = String::from("<!doctype html><title>Others</title><body><script>
        const code = (text) => URL.createObjectURL(new Blob([text], { type: 'text/javascript' }));
        const add = (kind) => document.body.appendChild(document.createElement(kind));
        const attempt = (at, way) => { try { way(at); } catch (error) { console.log(at, error); } };");
    let mut answers = vec![("/film", Clip), ("/calm", Page("<title>Calm</title>"))];
    for ((name, way), door) in OTHERS.iter().zip(&doors) {
        let at = format!("http://{}", door.address());
        page += &format!("attempt('{at}', (at) => {{ {way} }});\n");
        if REDIRECTED.contains(name) {
            answers.push((leak(format!("/{name}")), Redirect(leak(at))));
        }
    }
    answers.push(("/", Page(leak(page + "</script>"))));
    let site = Site::start(&answers);
    let profile = Profile::new(filter, json!({}));
    let browser = profile.start();
    browser.open(&site.url("/"));
    thread::sleep(DELAY / 2);
    browser.open(&site.url("/calm"));
    thread::sleep(DELAY / 4);
    let names = ways::names(&ways::visits(&doors));
    browser.close();
    names
}

#[test]
fn the_other_ways_to_a_tracker_are_closed_too() {
    let free = reached_with("");
    println!("without the filter: {}", free.join(", "));
    assert!(free.len() >= 18, "{free:?}");
    let blocked = reached_with(FILTER);
    println!("LEAKS: {}", blocked.join(", "));
    assert_eq!(blocked, [""; 0]);
}
