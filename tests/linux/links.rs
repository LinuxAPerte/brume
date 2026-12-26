use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    desk::{Desk, GESTURE},
    harness::wait_until,
    passwords::go,
    server::{Answer, Site},
};

/// The first visit leaves the cookies of a shop. Then, from another site, the upper half of the page is a link
/// to the shop, and the lower half is another one in a frame.
const PAGE: &str = r"<!doctype html><title>Links</title><style>a, iframe {
    position: fixed; left: 0; width: 100%; height: 50%; border: 0;
}</style><body><script>
const shop = `http://localhost:${location.port}`;
if (location.origin === shop) {
    document.cookie = 'lax=1; SameSite=Lax';
    document.cookie = 'strict=1; SameSite=Strict';
    location.href = `http://127.0.0.1:${location.port}/`;
} else {
    document.body.innerHTML = `<a style='top: 0' href='${shop}/linked'>Link</a>
        <iframe style='top: 50%' src='/frame'></iframe>`;
}
</script>";

const FRAME: &str = r"<!doctype html><body><a style='position: fixed; inset: 0'>Link</a><script>
document.querySelector('a').href = `http://localhost:${location.port}/framed`;
fetch('/ready');
</script>";

const LINKS: [&str; 2] = ["/linked", "/framed"];

/// Without choosing the new tabs, then going around all of them.
fn check_behind(memory_saver: &str, loads_at_once: bool) {
    for in_bubble in [false, true] {
        let text = Answer::Page("");
        let site = Site::start(&[
            ("/", Answer::Page(PAGE)),
            ("/frame", Answer::Page(FRAME)),
            ("/ready", text),
            ("/linked", text),
            ("/framed", text),
        ]);
        let count = || LINKS.map(|link| site.count(link));
        let settings = json!({ "memorySaver": memory_saver });
        let desk = Desk::start(&settings, &site.url_of("localhost", "/"));
        wait_until("the page", || site.count("/ready") == 1);
        thread::sleep(GESTURE);
        if in_bubble {
            desk.key("ctrl+shift+b");
            wait_until("the page in its bubble", || site.count("/ready") == 2);
            thread::sleep(GESTURE);
        }
        for y in [250, 650] {
            desk.click_with("ctrl", 640, y);
            desk.click_in_the_middle(640, y);
        }
        if loads_at_once && !in_bubble {
            wait_until("the links behind", || count() == [2, 2]);
        } else {
            assert_eq!(count(), [0, 0]);
        }
        for _ in 0..4 {
            desk.key("ctrl+Tab");
            thread::sleep(GESTURE);
        }
        if in_bubble {
            assert_eq!(count(), [0, 0]);
            continue;
        }
        wait_until("the links", || count() == [2, 2]);
        for request in site.requests() {
            if LINKS.contains(&request.path.as_str()) {
                assert_eq!(request.cookies.as_deref(), Some("lax=1"));
            }
        }
    }
}

#[test]
fn a_link_opened_behind_waits_in_the_economical_mode_and_never_leaves_a_bubble() {
    check_behind("economical", false);
}

#[test]
fn a_link_opened_behind_loads_at_once_and_never_leaves_a_bubble() {
    check_behind("balanced", true);
}

/// Three links side by side: the first two let the new page hold this one.
const FRONT: &str = r"<!doctype html><title>Front</title><style>a {
    position: fixed; top: 0; width: 33%; height: 100%;
}</style><body><script>
document.body.innerHTML = ['target=_blank rel=opener', 'target=named', ''].map((kind, index) =>
    `<a ${kind} style='left: ${index * 33}%' href='http://localhost:${location.port}/new'>Link</a>`).join('');
fetch('/ready');
</script>";

/// Tells what it knows of the page that it comes from, then sends it elsewhere.
const NEW: &str = r"<!doctype html><script>
fetch(`/told?${opener !== null},${document.referrer !== ''},${name}`);
if (opener) opener.location = '/moved';
</script>";

#[test]
fn a_page_opened_in_front_never_holds_the_one_it_comes_from() {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(FRONT)),
        ("/new", Answer::Page(NEW)),
        ("/ready", text),
        ("/told", text),
        ("/moved", text),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    for (x, opened) in [(417, 1), (762, 2), (1107, 3)] {
        desk.click_with("ctrl+shift", x, 400);
        wait_until("the page in front", || site.count("/new") == opened);
        thread::sleep(GESTURE);
        desk.key("ctrl+w");
    }
    assert_eq!(site.count("/told?false,false,"), 3);
    assert_eq!(site.count("/moved"), 0);

    // An ordinary click follows what the first link asks for.
    desk.click(417, 400);
    wait_until("the page sent elsewhere", || site.count("/moved") == 1);
}

/// A shop that shows a frame of another site. Each half of the screen is a link to the shop.
const SHOP: &str = r"<!doctype html><title>Shop</title><style>a, iframe {
    position: fixed; top: 0; width: 50%; height: 100%; border: 0;
}</style><body><script>
document.cookie = 'lax=1; SameSite=Lax';
document.cookie = 'strict=1; SameSite=Strict';
document.body.innerHTML = `<a style='left: 0' href='/linked'>Link</a>
    <iframe style='left: 50%' src='http://127.0.0.1:${location.port}/frame'></iframe>`;
</script>";

/// Tells the site when the user sees it.
const SEEN: &str = r"<!doctype html><title>Seen</title><script>
const tell = () => document.hidden || fetch('/seen');
tell();
document.onvisibilitychange = tell;
</script>";

type Gesture = fn(&Desk, u32, u32);

/// Every way to open a link in a tab, and whether this tab is the one that the user sees.
const GESTURES: [(&str, bool, Gesture); 7] = [
    ("Ctrl", false, |desk, x, y| desk.click_with("ctrl", x, y)),
    ("middle", false, |desk, x, y| desk.click_in_the_middle(x, y)),
    ("Ctrl Shift", true, |desk, x, y| {
        desk.click_with("ctrl+shift", x, y)
    }),
    ("Shift", true, |desk, x, y| desk.click_with("shift", x, y)),
    ("Shift middle", true, |desk, x, y| {
        desk.click_in_the_middle_with("shift", x, y)
    }),
    ("menu", true, |desk, x, y| {
        desk.click_on_the_right(x, y);
        desk.click(x + 110, y + 26);
    }),
    ("menu, behind", false, |desk, x, y| {
        desk.click_on_the_right(x, y);
        desk.click(x + 110, y + 58);
    }),
];

#[test]
fn a_link_of_a_frame_never_passes_for_one_of_the_page_around_it() {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(SHOP)),
        ("/frame", Answer::Page(FRAME)),
        ("/ready", text),
        ("/linked", Answer::Page(SEEN)),
        ("/framed", Answer::Page(SEEN)),
        ("/seen", text),
    ]);
    let desk = Desk::start(&json!({}), &site.url_of("localhost", "/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    for (link, x, cookies) in [
        ("/framed", 900, "lax=1"),
        ("/linked", 400, "lax=1; strict=1"),
    ] {
        for (name, is_in_front, gesture) in GESTURES {
            site.forget();
            gesture(&desk, x, 300);
            wait_until(&format!("{link}, {name}"), || site.count(link) == 1);
            thread::sleep(GESTURE);
            assert_eq!(
                site.count("/seen"),
                usize::from(is_in_front),
                "{link}, {name}"
            );
            let requests = site.requests();
            let request = requests.iter().find(|request| request.path == link);
            assert_eq!(
                request.unwrap().cookies.as_deref(),
                Some(cookies),
                "{link}, {name}"
            );
            if is_in_front {
                desk.key("ctrl+w");
            }
        }
    }
}

const SAVING: &str = r"<!doctype html><title>Saving</title><body>
<a download='saved.html' href='/file' style='position: fixed; inset: 0'>Save</a><script>fetch('/ready')</script>";

#[test]
fn a_link_that_saves_a_file_opens_no_tab() {
    let site = Site::start(&[
        ("/", Answer::Page(SAVING)),
        ("/ready", Answer::Page("")),
        ("/file", Answer::Page("<title>File</title>")),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    desk.click_with("ctrl", 640, 400);
    wait_until("the file", || desk.has_received("saved.html"));
    assert_eq!(site.count("/file"), 1);
}

/// A page of one color, all of it a link to another tab.
const WINDOWS: &str = r"<!doctype html><title>Windows</title><body style='background: #010203'>
<a target='_blank' href='/new' style='position: fixed; inset: 0'></a><script>fetch('/ready')</script>";

#[test]
fn a_bubble_says_that_it_opens_no_tab() {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(WINDOWS)),
        ("/ready", text),
        ("/new", text),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    desk.key("ctrl+shift+b");
    wait_until("the page in its bubble", || site.count("/ready") == 2);
    thread::sleep(GESTURE);
    // The message takes its place above the page.
    let top = || desk.pixels([1, 2, 3]).first().map_or(0, |place| place.1);
    wait_until("the drawing of the page", || top() > 0);
    let before = top();
    desk.click(640, 400);
    wait_until("the message", || top() > before + 20);
    assert_eq!(site.count("/new"), 0);
}

/// The browser removes what follows the user from this link to another site, or from where it leads, and the page stops
/// everything meanwhile.
const TRAP: &str = r"<!doctype html><title>Trap</title><style>a {
    position: fixed; left: 0; width: 100%; height: 50%;
}</style><body><script>
const shop = `http://localhost:${location.port}/shop?utm_source=x`;
document.body.innerHTML = `<a style='top: 0' href='${shop}'>Link</a><a style='top: 50%' href='/moved'>Moved</a>`;
onclick = () => {
    navigator.sendBeacon('/clicked');
    setInterval(stop, 5);
};
fetch('/ready');
</script>";

#[test]
fn a_page_never_stays_under_the_address_of_its_cleaned_link() {
    let text = Answer::Page("");
    let shop = Site::start(&[("/shop", Answer::HeldPage("<title>Shop</title>"))]);
    let address: &'static str = Box::leak(
        shop.url_of("localhost", "/shop?utm_source=x")
            .into_boxed_str(),
    );
    for (option, y) in [
        ("--web", 250),
        ("--web", 650),
        ("--native", 250),
        ("--native", 650),
    ] {
        let site = Site::start(&[
            ("/", Answer::Page(TRAP)),
            ("/ready", text),
            ("/clicked", text),
            ("/shop", Answer::HeldPage("<title>Shop</title>")),
            ("/moved", Answer::Redirect(address)),
        ]);
        let desk = Desk::start_with(&["--steered", option], &json!({}), &site.url("/"));
        wait_until("the page", || site.count("/ready") == 1);
        thread::sleep(GESTURE);
        desk.click(640, y);
        wait_until("the click", || site.count("/clicked") == 1);
        // The site never answers.
        for _ in 0..25 {
            let page = &desk.state()["page"];
            assert_eq!(page["url"], site.url("/"), "{option}, {y}");
            assert_eq!(page["title"], "Trap", "{option}, {y}");
            thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Four columns: a link, one for a new tab, one that leads elsewhere, and a form.
const WAYS: &str = r"<!doctype html><title>Ways</title><style>a, button {
    position: fixed; top: 0; width: 25%; height: 100%;
}</style><body>
<a style='left: 0' href='/linked?utm_source=x&id=1'>Link</a>
<a style='left: 25%' target=_blank href='/window?utm_source=x&id=1'>Window</a>
<a style='left: 50%' href='/moved'>Moved</a>
<form method=post action='/form?utm_source=x'><button style='left: 75%'>Send</button></form>
<script>fetch('/ready')</script>";

#[test]
fn what_follows_the_user_is_removed_on_every_way_to_a_page() {
    let told = Answer::Page("<script>fetch(`/told?${document.referrer}`)</script>");
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(WAYS)),
        ("/ready", text),
        ("/told", text),
        ("/typed", text),
        ("/linked", told),
        ("/window", text),
        ("/moved", Answer::Redirect("/arrived?utm_source=x&id=1")),
        ("/arrived", text),
        ("/form", text),
    ]);
    let desk = Desk::start_with(&["--steered"], &json!({}), &site.url("/"));
    let is_at = |path: &str| desk.state()["page"]["url"] == site.url(path);
    let arrives = |path: &str| {
        wait_until(path, || site.count(path) > 0 && is_at(path));
        thread::sleep(GESTURE);
    };
    let back = || {
        desk.key("alt+Left");
        wait_until("the first page", || is_at("/"));
        thread::sleep(GESTURE);
    };
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);

    desk.click(370, 400);
    arrives("/linked?id=1");
    wait_until("where the link comes from", || site.count("/told?") == 1);
    back();
    desk.key("F5");
    wait_until("the page again", || site.count("/ready") > 1);
    thread::sleep(GESTURE);
    desk.click_with("ctrl", 370, 400);
    wait_until("the link behind", || site.count("/linked?id=1") == 2);

    desk.click(890, 400);
    arrives("/arrived?id=1");
    back();
    desk.click(630, 400);
    arrives("/window?id=1");
    desk.key("ctrl+w");
    wait_until("the first page", || is_at("/"));
    thread::sleep(GESTURE);
    desk.click(1150, 400);
    arrives("/form?utm_source=x");

    go(&desk, &site.url("/typed?utm_source=x&id=1"));
    arrives("/typed?id=1");
    let kept: Vec<_> = site
        .requests()
        .into_iter()
        .map(|request| request.path)
        .collect();
    let is_followed = |path: &&String| path.contains("utm_source") && !path.starts_with("/form");
    assert_eq!(kept.iter().find(is_followed), None);
}
