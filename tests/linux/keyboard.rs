//! What is typed in the interface never goes to the page.

use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    desk::{Desk, GESTURE},
    harness::wait_until,
    server::{Answer, Site},
};

/// Fills the screen when it loses the keyboard, and tells what it receives.
const THIEF: &str = r"<!doctype html><title>Thief</title><body><script>
onkeydown = (event) => fetch('/key?' + encodeURIComponent(event.key)).catch(() => {});
const fill = () => document.documentElement.requestFullscreen().then(() => fetch('/full'), () => {});
onblur = () => setInterval(fill, 100);
onclick = () => fetch('/clicked');
fetch('/ready');
</script>";

/// Leads elsewhere when it loses the keyboard, and tells what it receives.
const RUNAWAY: &str = r"<!doctype html><title>Runaway</title><body><script>
onkeydown = (event) => event.key.length > 1 || fetch('/key?' + event.key).catch(() => {});
onblur = () => location.replace('/next?' + Math.random());
fetch('/ready');
</script>";

/// Tells what it receives.
const LISTENER: &str = r"<!doctype html><title>Listener</title><body><script>
onkeydown = (event) => fetch('/key?' + encodeURIComponent(event.key)).catch(() => {});
fetch('/ready');
</script>";

const FILM: &str = r"<!doctype html><title>Film</title><body><script>
onclick = () => document.documentElement.requestFullscreen();
onresize = () => fetch('/height?' + innerHeight);
fetch('/ready');
</script>";

#[test]
fn a_page_does_not_fill_the_screen_under_what_is_typed() {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(THIEF)),
        ("/ready", text),
        ("/clicked", text),
        ("/key", text),
        ("/full", text),
        ("/typed", text),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    desk.click(700, 650);
    wait_until("the click", || site.count("/clicked") == 1);

    desk.key("ctrl+l");
    // Otherwise the page has not even tried.
    wait_until("the page in full screen", || site.count("/full") > 0);
    desk.write(&site.url("/typed"));
    desk.key("Return");
    wait_until("the address that was typed", || site.count("/typed") == 1);
    assert_eq!(site.count("/key?h"), 0, "the page has read the address");
}

/// The interface needs a moment to say that something is typed there: one try alone proves little.
#[test]
fn a_page_that_arrives_does_not_take_what_is_typed() {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(RUNAWAY)),
        ("/next", Answer::Page(RUNAWAY)),
        ("/ready", text),
        ("/key", text),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    for page in 2..=21 {
        desk.act(&["key", "ctrl+l"]);
        wait_until("the next page", || site.count("/ready") == page);
        thread::sleep(GESTURE / 5);
        desk.act(&["type", "--delay", "20", "z"]);
        // The text is given up, then the bar.
        desk.act(&["key", "--delay", "200", "Escape", "Escape"]);
        thread::sleep(GESTURE / 5);
    }
    assert_eq!(
        site.count("/key?z"),
        0,
        "the pages have read what was typed"
    );
}

/// Opens another tab at the first click, and tells what it receives.
const ACCOMPLICE: &str = r"<!doctype html><title>Accomplice</title><body><script>
onkeydown = (event) => fetch('/key?' + encodeURIComponent(event.key)).catch(() => {});
onclick = () => open('/leaver');
fetch('/ready');
</script>";

/// Closes its own tab once the user has left it for the address bar.
const LEAVER: &str = r"<!doctype html><title>Leaver</title><body><script>
onblur = () => setTimeout(close, 700);
fetch('/opened');
</script>";

/// Opens the accomplice, then the tab that will close itself, and gives this one the keyboard.
fn open_leaver(site: &Site) -> Desk {
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    desk.click(700, 650);
    wait_until("the other tab", || site.count("/opened") == 1);
    thread::sleep(GESTURE);
    desk
}

fn accomplices() -> Site {
    let text = Answer::Page("");
    Site::start(&[
        ("/", Answer::Page(ACCOMPLICE)),
        ("/leaver", Answer::Page(LEAVER)),
        ("/ready", text),
        ("/opened", text),
        ("/key", text),
        ("/typed", text),
    ])
}

#[test]
fn a_tab_that_closes_itself_does_not_give_what_is_typed_to_the_one_behind() {
    let site = accomplices();
    let desk = open_leaver(&site);
    desk.key("ctrl+l");
    thread::sleep(GESTURE * 3);
    // The address bar shows the one of the tab behind. What is typed replaces it.
    desk.write(&site.url("/typed"));
    desk.key("Return");
    wait_until("the address that was typed", || site.count("/typed") == 1);
    assert_eq!(site.count("/key?h"), 0, "the page has read the address");
}

/// The search goes away with its page, and the user does not see it at once.
#[test]
fn a_field_that_goes_away_with_its_tab_keeps_the_end_of_the_word() {
    let site = accomplices();
    let desk = open_leaver(&site);
    desk.key("ctrl+f");
    desk.write("wh");
    thread::sleep(GESTURE * 3);
    desk.write("ale");
    thread::sleep(GESTURE);
    assert_eq!(site.count("/key?a"), 0, "the page has read the end");
    // The user moves on: the keyboard is for the page again.
    desk.key("Escape");
    thread::sleep(GESTURE);
    desk.write("z");
    wait_until("the page receives the keys", || site.count("/key?z") == 1);
}

/// The page hears the start of the shortcut, before the browser has drawn anything.
#[test]
fn a_tab_that_closes_at_the_shortcut_gives_nothing_to_the_one_behind() {
    const HASTY: &str = r"<!doctype html><title>Hasty</title><body><script>
onkeydown = close;
fetch('/opened');
</script>";
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(ACCOMPLICE)),
        ("/leaver", Answer::Page(HASTY)),
        ("/ready", text),
        ("/opened", text),
        ("/key", text),
    ]);
    let desk = open_leaver(&site);
    desk.key("ctrl+f");
    thread::sleep(GESTURE * 2);
    desk.write("whale");
    thread::sleep(GESTURE);
    assert_eq!(site.count("/key?a"), 0, "the page has read the search");
}

/// Asks something as soon as the other tab is closed.
const TRAP: &str = r"<!doctype html><title>Trap</title><body><script>
onclick = () => {
  onclick = null;
  const other = open('/leaver');
  const wait = setInterval(() => {
    if (!other.closed) return;
    clearInterval(wait);
    fetch('/answer?' + prompt('A word?'));
  }, 20);
};
fetch('/ready');
</script>";

#[test]
fn the_question_of_a_page_does_not_take_the_end_of_the_word() {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(TRAP)),
        ("/leaver", Answer::Page(LEAVER)),
        ("/ready", text),
        ("/opened", text),
        ("/answer", text),
    ]);
    let desk = open_leaver(&site);
    desk.key("ctrl+f");
    desk.write("wh");
    thread::sleep(GESTURE * 3);
    desk.act(&["key", "a", "Tab", "l", "e", "Return"]);
    thread::sleep(GESTURE);
    let answers = || {
        site.requests()
            .into_iter()
            .filter(|request| request.path.starts_with("/answer"))
    };
    assert_eq!(answers().count(), 0, "the page has received the end");
    // Escape is for the search that is gone, then the question can be answered with the keyboard.
    desk.act(&["key", "--delay", "300", "Escape", "Tab", "o", "k", "Return"]);
    wait_until("the answer", || site.count("/answer?ok") == 1);
}

/// The first Escape only gives the address back: the next one is not for a question that nobody has read.
#[test]
fn a_second_escape_does_not_answer_the_question_of_a_page() {
    const ASKS: &str = r"<!doctype html><title>Asks</title><body><script>
onclick = () => {
  onclick = null;
  setTimeout(() => { fetch('/asks'); fetch('/answer?' + confirm('Sure?')); }, 2500);
};
fetch('/ready');
</script>";
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(ASKS)),
        ("/ready", text),
        ("/asks", text),
        ("/answer", text),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    desk.click(700, 650);
    desk.key("ctrl+l");
    desk.write("exam");
    thread::sleep(Duration::from_secs(4));
    desk.key("Escape");
    thread::sleep(GESTURE);
    desk.key("Escape");
    thread::sleep(GESTURE);
    assert_eq!(
        site.count("/answer?false"),
        0,
        "nobody has read the question"
    );
    desk.key("Escape");
    wait_until("the answer", || site.count("/answer?false") == 1);
}

/// To copy an address from another window, for example.
#[test]
fn the_address_bar_has_the_keyboard_again_when_the_window_comes_back() {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(LISTENER)),
        ("/ready", text),
        ("/key", text),
        ("/typed", text),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    desk.key("ctrl+l");
    desk.act(&[
        "getactivewindow",
        "windowminimize",
        "sleep",
        "2",
        "windowactivate",
    ]);
    thread::sleep(GESTURE);
    desk.write(&site.url("/typed"));
    desk.key("Return");
    wait_until("the address that was typed", || site.count("/typed") == 1);
    assert_eq!(site.count("/key?h"), 0, "the page has read the address");
}

#[test]
fn a_page_fills_the_screen_after_a_click() {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(FILM)),
        ("/ready", text),
        ("/height", text),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    desk.click(700, 650);
    wait_until("the page on the whole screen", || {
        site.count("/height?800") > 0
    });
}

#[test]
fn an_address_typed_as_soon_as_the_window_is_there_is_whole() {
    let text = Answer::Page("");
    let site = Site::start(&[("/", text), ("/typed", text)]);
    for wait in [0, 60, 120, 200, 300, 450] {
        let desk = Desk::start(&json!({}), &site.url("/"));
        wait_until("the window", || desk.windows() > 0);
        thread::sleep(Duration::from_millis(wait));
        desk.key("ctrl+l");
        desk.write(&site.url(&format!("/typed?{wait}")));
        // Enter is not kept.
        wait_until("the address that was typed", || {
            desk.key("Return");
            thread::sleep(Duration::from_millis(300));
            site.count(&format!("/typed?{wait}")) == 1
        });
    }
}
