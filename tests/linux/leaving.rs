//! The page that the user leaves does not decide what comes next.

use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    desk::{Desk, GESTURE},
    harness::wait_until,
    passwords::go,
    server::{Answer, Site},
};

/// They hold the next page back in their own way.
const HOLDERS: [(&str, Answer); 4] = [
    (
        "/once",
        Answer::Page(
            r"<!doctype html><title>Once</title><script>
            onblur = () => setTimeout(() => location = '/elsewhere?once', 4000);
            fetch('/ready');
            </script>",
        ),
    ),
    (
        "/restless",
        Answer::Page(
            r"<!doctype html><title>Restless</title><script>
            setInterval(() => location = '/elsewhere?' + Math.random(), 20);
            fetch('/ready');
            </script>",
        ),
    ),
    (
        "/last-word",
        Answer::Page(
            r"<!doctype html><title>Last word</title><script>
            onbeforeunload = () => { location = '/elsewhere?last'; };
            fetch('/ready');
            </script>",
        ),
    ),
    ("/stopper", Answer::Page(STOPPER)),
];

/// It says that it is ready first: `stop` would also hold this back.
const STOPPER: &str = r"<!doctype html><title>Stopper</title><script>
fetch('/ready').finally(() => setInterval(stop, 20));
</script>";

/// Stops everything between any two messages of the engine.
const STORM: &str = r"<!doctype html><title>Storm</title><script>
fetch('/ready');
const { port1, port2 } = new MessageChannel();
port1.onmessage = () => { stop(); port2.postMessage(0); };
setTimeout(() => port2.postMessage(0), 200);
</script>";

/// These two guess the address that the user types, which follows their own: they ask for it, and stop it at once.
const GUESSER: &str = r"<!doctype html><title>Guesser</title><script>
onblur = () => setInterval(() => { location = decodeURI(location.search.slice(1)); stop(); }, 50);
fetch('/ready');
</script>";

const FRAMER: &str = r"<!doctype html><title>Framer</title><iframe hidden></iframe><script>
const frame = document.querySelector('iframe');
onblur = () => setInterval(() => { stop(); frame.src = decodeURI(location.search.slice(1)); }, 10);
fetch('/ready');
</script>";

/// Goes again and again to the page of its accomplice, whose address follows its own, and hears nothing in between.
const RELAY: &str = r"<!doctype html><title>Relay</title><script>
onblur = () => setInterval(() => {
    location = decodeURI(location.search.slice(1)) + '?' + Math.random();
    setTimeout(() => {
        const end = Date.now() + 1100;
        while (Date.now() < end);
    }, 30);
}, 1500);
fetch('/ready');
</script>";

/// Works for two seconds and a half before it lets the user go.
const BUSY: &str = r"<!doctype html><title>Busy</title><script>
onbeforeunload = () => {
    const end = Date.now() + 2500;
    while (Date.now() < end);
};
fetch('/ready');
</script>";

const ALIVE: &str = r"<!doctype html><title>Alive</title>
<script>setInterval(() => fetch('/alive'), 200)</script>";

/// Tells how many pages the button Back knows.
const WANTED: &str = r"<!doctype html><title>Wanted</title>
<script>fetch('/arrived?' + history.length)</script>";

/// Asks whether the user wants to leave, then leaves by itself when the user has stayed.
const ASKING: &str = r"<!doctype html><title>Asking</title><body><script>
onclick = () => fetch('/clicked');
onbeforeunload = (event) => {
    event.preventDefault();
    setTimeout(() => { onbeforeunload = null; location = '/moved'; }, 6000);
};
fetch('/ready');
</script>";

/// Says nothing in a frame.
const ALONE: &str = r"<!doctype html><title>Alone</title>
<script>if (top === self) fetch('/arrived')</script>";

/// Everything is a link to the address that follows its own.
const OUTSIDE: &str = r"<!doctype html><title>Outside</title>
<a style='position: fixed; inset: 0'>Link</a><script>
document.querySelector('a').href = decodeURI(location.search.slice(1));
fetch('/ready');
</script>";

/// The button that stops the page.
pub const STOP: (u32, u32) = (412, 34);

/// Everything is a link.
const LINK: &str = r"<!doctype html><title>Link</title>
<a href='/linked' style='position: fixed; inset: 0'>Link</a><script>fetch('/ready')</script>";

const LINKED: &str =
    r"<!doctype html><title>Linked</title><script>fetch('/linked-arrived')</script>";

/// The requests for a page, whatever follows its name.
fn asked(site: &Site, page: &str) -> Vec<String> {
    let paths = site.requests().into_iter().map(|request| request.path);
    paths.filter(|path| path.starts_with(page)).collect()
}

#[test]
fn a_page_does_not_hold_back_the_one_that_the_user_opens() {
    let text = Answer::Page("");
    let mut answers = HOLDERS.to_vec();
    answers.extend([
        ("/", Answer::Page(LINK)),
        ("/ready", text),
        ("/elsewhere", Answer::Silence),
    ]);
    let first = Site::start(&answers);
    let next = Site::start(&[("/wanted", Answer::HeldPage(WANTED)), ("/arrived", text)]);
    let desk = Desk::start(&json!({}), &first.url("/"));
    wait_until("the first page", || first.count("/ready") == 1);
    thread::sleep(GESTURE);
    for (count, (holder, _)) in (1..).zip(HOLDERS) {
        next.mend(false);
        go(&desk, &first.url(holder));
        wait_until(holder, || first.count("/ready") == count + 1);
        thread::sleep(GESTURE);
        next.forget();
        go(&desk, &next.url("/wanted"));
        wait_until("the address of the user", || next.count("/wanted") > 0);
        // Without this, the page could come before the script does anything.
        thread::sleep(Duration::from_secs(5));
        next.mend(true);
        wait_until("the page of the user", || {
            !asked(&next, "/arrived").is_empty()
        });
        assert!(next.count("/wanted") <= 2, "{holder}: opened without end");
        let visits = format!("/arrived?{}", 2 * count + 1);
        assert_eq!(
            asked(&next, "/arrived"),
            [visits],
            "{holder}: the button Back"
        );
    }
}

/// Another site needs another program: the engine starts its page later, and says less about it.
#[test]
fn a_page_that_stops_everything_does_not_stay_under_the_address_of_another_site() {
    let text = Answer::Page("");
    for interface in ["--web", "--native"] {
        let first = Site::start(&[
            ("/stopper", Answer::Page(STOPPER)),
            ("/storm", Answer::Page(STORM)),
            ("/ready", text),
        ]);
        let next = Site::start(&[("/wanted", Answer::Page(WANTED)), ("/arrived", text)]);
        let desk = Desk::start_with(&[interface], &json!({}), &first.url("/stopper"));
        for (count, holder) in (1..).zip(["/stopper", "/storm"]) {
            if count > 1 {
                go(&desk, &first.url(holder));
            }
            wait_until(holder, || first.count("/ready") == count);
            thread::sleep(GESTURE);
            next.forget();
            go(&desk, &next.url_of("localhost", "/wanted"));
            wait_until("the page of the user", || {
                !asked(&next, "/arrived").is_empty()
            });
            assert_eq!(next.count("/wanted"), 1, "{interface} {holder}");
        }
    }
}

#[test]
fn a_page_that_guesses_the_address_does_not_stay_under_it() {
    let text = Answer::Page("");
    for interface in ["--web", "--native"] {
        for (holder, page) in [("/guesser", GUESSER), ("/framer", FRAMER)] {
            let first = Site::start(&[(holder, Answer::Page(page)), ("/ready", text)]);
            let next = Site::start(&[("/wanted", Answer::Page(ALONE)), ("/arrived", text)]);
            let wanted = next.url_of("localhost", "/wanted");
            let address = format!("{}?{wanted}", first.url(holder));
            let desk = Desk::start_with(&[interface], &json!({}), &address);
            wait_until(holder, || first.count("/ready") == 1);
            thread::sleep(GESTURE);
            go(&desk, &wanted);
            wait_until(
                &format!("the page of the user, {interface} {holder}"),
                || next.count("/arrived") > 0,
            );
        }
    }
}

/// Its page is already on its way, and the one being left cannot hear that another one was asked for. Several times: the
/// moment that matters is the start of a program.
#[test]
fn the_accomplice_of_a_page_does_not_stay_under_the_address_of_the_user() {
    let text = Answer::Page("");
    for turn in 0..6 {
        let interface = ["--web", "--native"][turn % 2];
        let first = Site::start(&[("/relay", Answer::Page(RELAY)), ("/ready", text)]);
        let other = Site::start(&[("/accomplice", Answer::HeldPage(ALIVE)), ("/alive", text)]);
        let next = Site::start(&[("/wanted", Answer::HeldPage(WANTED)), ("/arrived", text)]);
        let accomplice = other.url_of("localhost", "/accomplice");
        let address = format!("{}?{accomplice}", first.url("/relay"));
        let desk = Desk::start_with(&[interface], &json!({}), &address);
        wait_until("the first page", || first.count("/ready") == 1);
        thread::sleep(GESTURE);
        go(&desk, &next.url_of("localhost", "/wanted"));
        other.mend(true);
        thread::sleep(Duration::from_millis(2000 + 250 * turn as u64));
        next.mend(true);
        wait_until(&format!("the page of the user, turn {turn}"), || {
            !asked(&next, "/arrived").is_empty()
        });
        thread::sleep(Duration::from_secs(1));
        other.forget();
        thread::sleep(Duration::from_secs(1));
        assert_eq!(other.count("/alive"), 0, "turn {turn}: it still lives");
    }
}

/// The page of another site needs a program, which takes time.
#[test]
fn a_link_to_another_site_gives_up_the_page_that_was_coming() {
    let text = Answer::Page("");
    for interface in ["--web", "--native"] {
        let first = Site::start(&[("/outside", Answer::Page(OUTSIDE)), ("/ready", text)]);
        let next = Site::start(&[
            ("/wanted", Answer::Silence),
            ("/linked", Answer::Page(LINKED)),
            ("/linked-arrived", text),
        ]);
        let linked = next.url_of("localhost", "/linked");
        let address = format!("{}?{linked}", first.url("/outside"));
        let desk = Desk::start_with(&[interface], &json!({}), &address);
        wait_until("the first page", || first.count("/ready") == 1);
        thread::sleep(GESTURE);
        go(&desk, &next.url_of("localhost", "/wanted"));
        wait_until("the address of the user", || next.count("/wanted") == 1);
        thread::sleep(GESTURE);
        desk.click(640, 450);
        thread::sleep(Duration::from_secs(4));
        let requests = [next.count("/wanted"), next.count("/linked")];
        assert_eq!(requests, [1, 1], "{interface}: asked");
        assert_eq!(next.count("/linked-arrived"), 1, "{interface}: came");
    }
}

/// It must not be taken for one that holds the next page back.
#[test]
fn a_page_that_works_for_long_before_it_leaves_is_left_in_peace() {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(BUSY)),
        ("/ready", text),
        ("/leaving", text),
        ("/wanted", Answer::Page(WANTED)),
        ("/arrived", text),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    go(&desk, &site.url("/wanted"));
    wait_until("the page of the user", || {
        !asked(&site, "/arrived").is_empty()
    });
    assert_eq!(asked(&site, "/arrived"), ["/arrived?2"]);
    assert_eq!(site.count("/wanted"), 1);
}

/// A file or an empty answer leaves the page on the screen, which was not held back by anything.
#[test]
fn an_address_that_gives_no_page_leaves_the_one_on_the_screen() {
    let text = Answer::Page("");
    let site = Site::start(&[("/", Answer::Page(ALIVE)), ("/alive", text)]);
    let others = [
        ("/file", Answer::File),
        ("/nothing", Answer::Reply("204 No Content", "")),
    ];
    let other = Site::start(&others);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/alive") > 0);
    thread::sleep(GESTURE);
    for (path, _) in others {
        for host in ["127.0.0.1", "localhost"] {
            other.forget();
            go(&desk, &other.url_of(host, path));
            wait_until(path, || other.count(path) == 1);
            // Longer than the browser waits for a page that does not come.
            thread::sleep(Duration::from_secs(2));
            site.forget();
            wait_until("the page on the screen", || site.count("/alive") > 1);
            assert_eq!(other.count(path), 1, "{path} of {host}");
        }
    }
}

#[test]
fn a_link_or_a_stop_still_gives_up_the_page_that_was_coming() {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(LINK)),
        ("/ready", text),
        ("/linked", Answer::Page(LINKED)),
        ("/linked-arrived", text),
        ("/wanted", Answer::HeldPage(WANTED)),
        ("/arrived", text),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    go(&desk, &site.url("/wanted"));
    wait_until("the address of the user", || site.count("/wanted") == 1);
    thread::sleep(GESTURE);
    desk.click(STOP.0, STOP.1);
    thread::sleep(Duration::from_secs(1));
    go(&desk, &site.url("/wanted?again"));
    wait_until("the other address", || site.count("/wanted?again") == 1);
    thread::sleep(GESTURE);
    // The first click may only close the list of the address bar.
    wait_until("the page of the link", || {
        desk.click(640, 450);
        site.count("/linked-arrived") > 0
    });
    site.mend(true);
    thread::sleep(Duration::from_secs(1));
    assert_eq!(asked(&site, "/wanted"), ["/wanted", "/wanted?again"]);
    assert!(asked(&site, "/arrived").is_empty(), "came back");
}

#[test]
fn a_page_that_the_user_did_not_leave_goes_where_it_wants() {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(ASKING)),
        ("/ready", text),
        ("/clicked", text),
        ("/moved", text),
        ("/wanted", Answer::Page(WANTED)),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    // The engine only lets a page ask once the user has done something there.
    wait_until("the click", || {
        desk.click(640, 450);
        site.count("/clicked") > 0
    });
    go(&desk, &site.url("/wanted"));
    thread::sleep(GESTURE);
    desk.key("Escape");
    wait_until("the page that left by itself", || site.count("/moved") == 1);
    thread::sleep(Duration::from_secs(2));
    // Opens again the address of the tab.
    desk.key("ctrl+shift+b");
    wait_until("the bubble", || {
        site.count("/moved") + asked(&site, "/wanted").len() > 1
    });
    assert_eq!(site.count("/moved"), 2, "another address was shown");
    assert!(asked(&site, "/wanted").is_empty(), "came back");
}
