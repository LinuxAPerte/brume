//! Hidden tabs that give their memory back. The delays are shortened: one second before the scripts stop,
//! three before the view is closed.

mod alive;
mod arrivals;
mod delays;
mod picture;
mod reading;
mod returns;
mod shortage;
mod work;

use serde_json::json;

use crate::{
    harness::{
        Browser,
        profile::{Profile, devices},
    },
    sealed,
    server::{Answer::*, Site},
};

const DELAYS: [&str; 2] = ["--sleep-after", "1,3"];

const TALL: &str = "<title>Tall</title><body style='height: 9000px'><a href=/next id=next>next</a><svg><path /></svg>
    <script>
      const count = Number(sessionStorage.getItem('count') ?? 0) + 1;
      sessionStorage.setItem('count', count);
      window.count = count;
    </script>";
const FORM: &str = "<title>Form</title><input id=field><div contenteditable id=text></div>";
const FRAME: &str = "<title>Frame</title><iframe src=/form></iframe>";
const SOUND: &str = "<title>Sound</title><button id=play onclick=\"
    const audio = new AudioContext(); const tone = audio.createOscillator();
    tone.connect(audio.destination); tone.start()\">x</button>";
const VIDEO: &str = "<title>Video</title><canvas id=canvas></canvas><video muted id=video></video>
    <script>
      canvas.getContext('2d').fillRect(0, 0, 9, 9);
      video.srcObject = canvas.captureStream(5);
      video.play();
    </script>";
const CALL: &str = "<title>Call</title><button id=ask onclick=\"
    navigator.mediaDevices.getUserMedia({ audio: true }).then(
      () => { document.title = 'answered' }, () => { document.title = 'answered' })\">x</button>";

fn site() -> Site {
    Site::start(&[
        ("/before", Page("<title>Before</title>")),
        ("/tall", Page(TALL)),
        ("/next", Page("<title>Next</title>")),
        ("/form", Page(FORM)),
        ("/frame", Page(FRAME)),
        ("/sound", Page(SOUND)),
        ("/video", Page(VIDEO)),
        ("/call", Page(CALL)),
        ("/front", Page("<title>Front</title>")),
        (
            "/send",
            Page("<title>Send</title><form method=post action=/answer><button id=send>"),
        ),
        ("/answer", Page("<title>Answer</title>")),
        (
            "/opener",
            Page("<title>Opener</title><a id=open onclick=\"window.open('/before')\">x</a>"),
        ),
    ])
}

/// Step of the sleep of the tab that has this title.
fn step(title: &str) -> String {
    format!("S.tabs.list.find((tab) => tab.title === '{title}').sleep")
}

fn wait_for_step(browser: &Browser, title: &str, expected: &str) {
    browser.until(&format!("{} === '{expected}'", step(title)));
}

fn select(browser: &Browser, title: &str) {
    let id = browser.get(&format!(
        "S.tabs.list.find((tab) => tab.title === '{title}').id"
    ));
    browser.send("select-tab", json!({ "id": id }));
}

/// Leaves the pages behind another one for longer than the last step.
fn hide_until_others_close(browser: &Browser, site: &Site) {
    browser.open_tab(&site.url("/next"));
    browser.open_tab(&site.url("/front"));
    wait_for_step(browser, "Next", "closed");
    // The other tabs were hidden before this one: each of them had its turn twice.
    std::thread::sleep(std::time::Duration::from_secs(1));
}

#[test]
fn a_hidden_tab_comes_back_as_it_was() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&DELAYS);
    browser.open(&site.url("/before"));
    let page = browser.open(&site.url("/tall"));
    page.eval("scrollTo(0, 5000)");
    page.eval("sessionStorage.setItem('basket', 'a \\'lamp\\' </script>')");
    browser.open_tab(&site.url("/front"));
    for expected in ["light", "suspended", "closed"] {
        wait_for_step(&browser, "Tall", expected);
    }
    assert_eq!(site.count("/tall"), 1);

    select(&browser, "Tall");
    let page = browser.loaded(&site.url("/tall"));
    page.until("scrollY === 5000");
    assert_eq!(site.count("/tall"), 2);
    assert_eq!(page.eval("window.count"), 2);
    assert_eq!(
        page.eval("sessionStorage.getItem('basket')"),
        "a 'lamp' </script>"
    );
    assert_eq!(browser.get(&step("Tall")), "awake");

    // What was given back does not come again in the next pages.
    page.eval("sessionStorage.clear()");
    page.eval("location.reload()");
    browser.until("!S.page.loading");
    browser.page(&site.url("/tall")).until("window.count === 1");

    browser.until("S.page.canGoBack && !S.page.canGoForward");
    browser.run("back");
    browser.loaded(&site.url("/before"));
    browser.until("!S.page.canGoBack && S.page.canGoForward");
    browser.run("forward");
    let page = browser.loaded(&site.url("/tall"));
    page.click("#next");
    browser.loaded(&site.url("/next"));
    browser.until("S.page.canGoBack && !S.page.canGoForward");
    browser.close();
}

#[test]
fn a_page_that_is_used_stays_awake() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&[&DELAYS, devices()].concat());
    let page = browser.open(&site.url("/form"));
    page.eval("document.querySelector('#text').focus()");
    page.type_text("unfinished");
    let page = browser.open_tab(&site.url("/sound"));
    // Nothing is heard: the tab is silenced first.
    let id = browser.get("S.tabs.active");
    browser.send("mute-tab", json!({ "id": id, "muted": true }));
    browser.until("S.tabs.list.at(-1).muted");
    page.click("#play");
    browser.until("S.tabs.list.at(-1).playing");
    browser.open_tab(&site.url("/video"));
    browser.open_tab(&site.url("/call")).click("#ask");
    browser.until("S.question?.permission === 'microphone'");
    let question = browser.get("S.question.id");
    browser.send(
        "answer-permission",
        json!({ "id": question, "allow": true, "remember": false }),
    );
    browser.until("S.page.title === 'answered'");
    hide_until_others_close(&browser, &site);
    for title in ["Form", "Sound", "Video", "answered"] {
        assert_eq!(browser.get(&step(title)), "awake", "{title}");
    }
    browser.close_with_a_text();
}

#[test]
fn a_page_that_cannot_come_back_is_only_stopped() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&DELAYS);
    browser.open(&site.url("/send")).click("#send");
    browser.loaded(&site.url("/answer"));
    browser.open_tab(&site.url("/opener")).click("#open");
    browser.until("S.page.title === 'Before'");
    hide_until_others_close(&browser, &site);
    for title in ["Answer", "Opener", "Before"] {
        assert_eq!(browser.get(&step(title)), "suspended", "{title}");
    }
    select(&browser, "Answer");
    browser.until("S.page.title === 'Answer'");
    let page = browser.page(&site.url("/answer"));
    page.until("document.visibilityState === 'visible'");
    assert_eq!(site.count("/answer"), 1);
    browser.close();
}

#[test]
fn a_text_that_was_erased_does_not_count() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&DELAYS);
    let page = browser.open(&site.url("/form"));
    page.eval("document.querySelector('#field').focus()");
    page.type_text("x");
    page.eval("document.execCommand('delete')");
    browser.open_tab(&site.url("/front"));
    wait_for_step(&browser, "Form", "closed");
    browser.close();
}

#[test]
fn a_tab_comes_back_silent_and_zoomed() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&DELAYS);
    let page = browser.open(&site.url("/sound"));
    let id = browser.get("S.tabs.active");
    browser.send("mute-tab", json!({ "id": id, "muted": true }));
    let plain = page.eval("devicePixelRatio");
    browser.run("zoom-in");
    browser.until("S.tabs.list[0].muted && S.page.zoom > 100");
    // The interface knows the zoom before the page has it.
    page.until(&format!("devicePixelRatio > {plain}"));
    let ratio = page.eval("devicePixelRatio");
    browser.open_tab(&site.url("/front"));
    wait_for_step(&browser, "Sound", "closed");
    select(&browser, "Sound");
    let page = browser.loaded(&site.url("/sound"));
    page.until(&format!("devicePixelRatio === {ratio}"));
    // The engine says whether it is heard when the page plays.
    browser.until("!S.page.loading");
    page.click("#play");
    browser.until("S.tabs.list[0].playing");
    assert_eq!(browser.get("S.tabs.list[0].muted"), true);
    browser.close();
}

#[test]
fn the_user_chooses_what_sleeps() {
    let site = site();
    let profile = Profile::new("", json!({ "memorySaver": "off" }));
    let browser = profile.start_with(&DELAYS);
    browser.open(&site.url("/tall"));
    browser.open_tab(&site.url("/front"));
    std::thread::sleep(std::time::Duration::from_secs(4));
    assert_eq!(browser.get(&step("Tall")), "awake");

    browser.send(
        "set-site",
        json!({ "site": "127.0.0.1", "list": "awake", "included": true }),
    );
    browser.set("memorySaver", json!("balanced"));
    std::thread::sleep(std::time::Duration::from_secs(4));
    assert_eq!(browser.get(&step("Tall")), "awake");

    browser.send(
        "set-site",
        json!({ "site": "127.0.0.1", "list": "awake", "included": false }),
    );
    wait_for_step(&browser, "Tall", "closed");
    browser.set("memorySaver", json!("off"));
    select(&browser, "Tall");
    browser.loaded(&site.url("/tall"));
    browser.close();
}

#[test]
fn a_tab_that_sleeps_forgets_and_holds_again() {
    let other = Site::start(&[]);
    let html = "<input id=field type=email>";
    let site = Site::start(&[
        ("/", Page(sealed::page(&other, html))),
        ("/front", Page("<title>Front</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--sleep-after", "1,3"]);
    let view = browser.open(&site.url("/"));
    sealed::type_in(&view, "#field", sealed::EMAIL);
    let tab = browser.get("S.page.tab");
    let step = format!("S.tabs.list.find((tab) => tab.id === {tab}).sleep");
    browser.open_tab(&site.url("/front"));
    std::thread::sleep(std::time::Duration::from_secs(5));
    assert_eq!(browser.get(&step), "awake");
    // What was typed is still held, although the user looks at another page.
    view.eval("post('/hidden', field.value).then(() => 0)");
    std::thread::sleep(std::time::Duration::from_millis(600));
    assert_eq!(sealed::received(&other), [""; 0]);
    browser.send("select-tab", json!({ "id": tab }));
    assert_eq!(sealed::stopped(&browser), json!(["localhost", "email"]));

    // Without its text, the page has nothing to lose.
    view.click("#field");
    view.eval("field.select()");
    let key = |kind: &str| {
        let key =
            json!({ "type": kind, "key": "Delete", "code": "Delete", "windowsVirtualKeyCode": 46 });
        view.call("Input.dispatchKeyEvent", key);
    };
    key("keyDown");
    key("keyUp");
    view.until("field.value === ''");
    browser.open_tab(&site.url("/front"));
    browser.until(&format!("{step} === 'closed'"));
    browser.send("select-tab", json!({ "id": tab }));
    let view = browser.loaded(&site.url("/"));
    assert_eq!(browser.get("S.page.sealed"), json!([]));
    sealed::type_in(&view, "#field", sealed::EMAIL);
    view.eval("post('/again', field.value).then(() => 0)");
    assert_eq!(sealed::stopped(&browser), json!(["localhost", "email"]));
    assert_eq!(sealed::received(&other), [""; 0]);
    browser.close_with_a_text();
}

/// The same when the answer to a question of Brume brings the click: it reads the fields before a request leaves.
#[test]
fn a_hidden_page_is_not_clicked_by_an_answer_either() {
    let other = Site::start(&[]);
    let sender = format!(
        "<title>Sender</title><p>Text</p><input id=field oninput=\"
         fetch('{}?' + field.value, {{ mode: 'no-cors' }}).catch(() => 0)\">",
        other.url_of("localhost", "/taken")
    );
    let front = Site::start(&[("/sender", Page(sender.leak()))]);
    let site = site();
    let profile = Profile::new("", json!({ "memorySaver": "economical" }));
    let browser = profile.start_with(&DELAYS);
    let hidden = browser.open(&site.url("/video"));
    let front = browser.open_tab(&front.url("/sender"));
    front.click("#field");
    for _ in 0..24 {
        front.type_text("a");
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    assert_eq!(other.count("/taken"), 0);
    let clicked = hidden.eval("navigator.userActivation.hasBeenActive");
    assert_eq!(clicked, false);
}

/// A hidden page that is asked whether it can sleep does not receive what the user does in another one.
#[test]
fn a_hidden_page_is_not_clicked_while_the_user_types_elsewhere() {
    let site = site();
    let profile = Profile::new("", json!({ "memorySaver": "economical" }));
    let browser = profile.start_with(&DELAYS);
    let hidden = browser.open(&site.url("/video"));
    let front = browser.open_tab(&site.url("/form"));
    front.click("#field");
    for _ in 0..20 {
        front.type_text("a");
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    let clicked = hidden.eval("navigator.userActivation.hasBeenActive");
    assert_eq!(clicked, false);
}
