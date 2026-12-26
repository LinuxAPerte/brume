//! Pages that want a name and a password, typed on a real keyboard.

use std::{
    io::{BufRead, BufReader, Write},
    net::{Ipv4Addr, TcpListener},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use serde_json::json;

use crate::{
    PAPER,
    desk::{Desk, GESTURE},
    harness::{slowness, wait_until},
    server::{Answer, PASSWORD, Site, USER},
};

const OPENED: &str = "<title>Opened</title><script>fetch('/opened')</script>";
const REFUSED: &str = "<title>Refused</title><script>fetch('/declined')</script>";

fn site() -> Site {
    Site::start(&[
        ("/", Answer::Page("<title>First</title>")),
        ("/locked", Answer::Locked(OPENED, REFUSED)),
        ("/opened", Answer::Page("")),
        ("/declined", Answer::Page("")),
    ])
}

/// The list under the address bar has the same color, but ends higher.
fn asks(desk: &Desk) -> bool {
    let paper = desk.pixels(PAPER).into_iter();
    paper.filter(|&(_, y)| y > 250).count() > 30_000
}

/// Waits for the question of the site, and answers it.
#[track_caller]
fn sign_in(desk: &Desk, password: &str) {
    wait_until("the question of the site", || asks(desk));
    thread::sleep(GESTURE);
    desk.write(USER);
    desk.key("Tab");
    desk.write(password);
    desk.key("Return");
}

pub fn go(desk: &Desk, address: &str) {
    desk.key("ctrl+l");
    desk.write(address);
    desk.key("Return");
}

#[test]
fn a_site_asks_again_after_a_wrong_password_and_after_a_cancel() {
    let site = site();
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the first page", || site.count("/") == 1);
    thread::sleep(GESTURE);
    go(&desk, &site.url("/locked"));
    wait_until("the question of the site", || asks(&desk));
    thread::sleep(GESTURE);
    desk.key("Escape");
    wait_until("what the site says without a password", || {
        site.count("/declined") == 1
    });
    assert!(!asks(&desk));

    go(&desk, &site.url("/locked"));
    sign_in(&desk, "candle-1789-wick");
    // The first question stays on the screen until the site has refused its answer.
    wait_until("the wrong password", || site.count("/locked") == 3);
    sign_in(&desk, PASSWORD);
    wait_until("the page", || site.count("/opened") == 1);
    assert_eq!(site.count("/declined"), 1);
}

/// The page receives the keyboard when an address is asked for, and the question takes it back. The question once came
/// before the interface had learned that the keyboard was gone, but not each time: one question alone proves little.
#[test]
fn a_question_always_has_the_keyboard() {
    // A password is kept for its site: each question needs another one.
    let sites: Vec<Site> = (0..20).map(|_| site()).collect();
    let desk = Desk::start(&json!({}), &sites[0].url("/"));
    wait_until("the first page", || sites[0].count("/") == 1);
    thread::sleep(GESTURE);
    // Quicker than the other tests, which would take minutes.
    let rest = || thread::sleep(Duration::from_millis(400) * slowness());
    for (rank, site) in sites.iter().enumerate() {
        desk.act(&["key", "ctrl+l"]);
        rest();
        desk.act(&["type", "--delay", "10", &site.url("/locked")]);
        rest();
        desk.act(&["key", "Return"]);
        wait_until("the question of the site", || asks(&desk));
        rest();
        desk.act(&["type", "--delay", "10", USER]);
        desk.act(&["key", "Tab"]);
        desk.act(&["type", "--delay", "10", PASSWORD]);
        desk.act(&["key", "Return"]);
        wait_until(&format!("the page {rank}"), || site.count("/opened") == 1);
        rest();
    }
}

/// The field of a new tab has the keyboard, and goes away with it. The user has written nothing there that a question could take.
#[test]
fn a_question_has_the_keyboard_when_the_user_comes_back_to_its_tab() {
    // A password is kept for its site: each question needs another one.
    let ways = [
        &["ctrl+t", "ctrl+w"][..],
        &["ctrl+t", "ctrl+Tab"],
        &["ctrl+t", "ctrl+1"],
        &["ctrl+t", "ctrl+1", "ctrl+w", "ctrl+shift+t"],
    ];
    let sites = ways.map(|_| site());
    let desk = Desk::start(&json!({}), &sites[0].url("/"));
    wait_until("the first page", || sites[0].count("/") == 1);
    thread::sleep(GESTURE);
    for (way, site) in ways.iter().zip(&sites) {
        go(&desk, &site.url("/locked"));
        wait_until("the question of the site", || asks(&desk));
        thread::sleep(GESTURE);
        for keys in *way {
            desk.key(keys);
        }
        sign_in(&desk, PASSWORD);
        wait_until(&way.join(", "), || site.count("/opened") == 1);
        thread::sleep(GESTURE);
    }
}

/// The engine still gives the address of the first page while the other one asks.
#[test]
fn another_site_asks_when_a_page_leads_to_it() {
    let ways = [
        "<a href='ADDRESS' style='position: fixed; inset: 0'>There</a>",
        "<script>onclick = () => location = 'ADDRESS'</script>",
        "<form method=post action='ADDRESS'><button style='position: fixed; inset: 0'>There</button></form>",
        "<a href='/moved' style='position: fixed; inset: 0'>There</a>",
    ];
    let led = ways.map(|way| {
        let other = site();
        let address = other.url("/locked").replace("127.0.0.1", "localhost");
        let page = format!(
            "<!doctype html><title>First</title><body>{way}<script>fetch('/ready')</script>"
        );
        let first = Site::start(&[
            ("/", Answer::Page(page.replace("ADDRESS", &address).leak())),
            ("/moved", Answer::Redirect(address.leak())),
            ("/ready", Answer::Page("")),
        ]);
        (way, first, other)
    });
    let desk = Desk::start(&json!({}), &led[0].1.url("/"));
    for (rank, (way, first, other)) in led.iter().enumerate() {
        if rank > 0 {
            go(&desk, &first.url("/"));
        }
        wait_until("the first page", || first.count("/ready") == 1);
        thread::sleep(GESTURE);
        desk.click(760, 600);
        sign_in(&desk, PASSWORD);
        wait_until(way, || other.count("/opened") == 1);
    }
}

/// Its question would look like one of the page.
#[test]
fn what_another_site_puts_in_a_page_never_asks() {
    let other = site();
    let address = other.url("/locked").replace("127.0.0.1", "localhost");
    let page = format!(
        "<!doctype html><title>Page</title><img src='{address}?1'><iframe src='{address}?2'></iframe>"
    );
    let first = Site::start(&[("/", Answer::Page(page.leak()))]);
    let desk = Desk::start(&json!({}), &first.url("/"));
    wait_until("the image and the frame", || {
        ["/locked?1", "/locked?2"]
            .iter()
            .all(|path| other.count(path) > 0)
    });
    for _ in 0..4 {
        thread::sleep(GESTURE);
        assert!(!asks(&desk));
    }
}

/// The question would look like one of the page, and Brume cannot give a password to a proxy.
#[test]
fn the_proxy_of_the_system_asks_nothing_under_the_name_of_the_page() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::<Mutex<Vec<String>>>::default();
    let list = asked.clone();
    thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let lines = BufReader::new(&stream).lines().map_while(Result::ok);
            list.lock()
                .unwrap()
                .extend(lines.take_while(|line| !line.is_empty()));
            let _ = (&stream).write_all(
                b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"Your bank\"\r\n\
                  Content-Length: 0\r\nConnection: close\r\n\r\n",
            );
        }
    });
    let settings = json!({ "httpSites": ["example.com"] });
    let desk = Desk::start_behind(Some(&address), &[], &settings, "http://example.com/");
    let has = |text: &str| {
        let lines = asked.lock().unwrap();
        lines
            .iter()
            .any(|line| line.to_ascii_lowercase().contains(text))
    };
    wait_until("the proxy", || has("example.com"));
    wait_until("the end of the wait", || !desk.moves());
    desk.write(USER);
    desk.key("Tab");
    desk.write(PASSWORD);
    desk.key("Return");
    assert!(!has("authorization"), "{asked:?}");
    // Nobody but the browser gave the page up: it does not open it again.
    let lines = asked.lock().unwrap();
    let pages = lines.iter().filter(|line| line.starts_with("GET "));
    assert_eq!(pages.count(), 1, "{lines:?}");
}
