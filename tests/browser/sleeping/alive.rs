//! A page that still lives while nobody looks at it is never closed.

use std::{thread, time::Duration};

use serde_json::json;

use super::{DELAYS, hide_until_others_close, select, site, step};
use crate::{
    harness::{Browser, profile::Profile},
    server::{Answer::*, Site},
};

const SOCKET: &str = "<title>Socket</title><script>
    const socket = new WebSocket(`ws://${location.host}/chat`);
    socket.onopen = () => { window.isOpen = true }</script>";
const NEWS: &str = "<title>News</title><script>
    const news = new EventSource('/news');
    news.onopen = () => { window.isOpen = true }</script>";
const WAITING: &str = "<title>Waiting</title><script>fetch('/silence')</script>";
/// The clock of a worker does not slow down when the page is hidden.
const TITLE: &str = "<title>0 messages</title><script>
    const clock = new Worker(URL.createObjectURL(new Blob(['setInterval(() => postMessage(0), 100)'])));
    let count = 0;
    clock.onmessage = () => { if (document.hidden) document.title = `${++count} messages` }</script>";
const ANSWER: &str = "<title>Slow</title><button id=press onclick=\"
    fetch('/held').then((answer) => answer.text()).then(() => { window.isDone = true })\">x</button>";
const NOTIFIES: &str = "<title>N</title><button id=ask onclick=\"
    Notification.requestPermission().then((answer) => { document.title = answer })\">x</button>";
const SHARES: &str = "<title>Shares</title><button id=press onclick=\"
    navigator.mediaDevices.getDisplayMedia().catch(() => {})\">x</button>";

fn assert_steps(browser: &Browser, expected: &[(&str, &str)]) {
    let steps = expected
        .iter()
        .map(|(title, _)| (*title, browser.get(&step(title))));
    let steps: Vec<_> = steps
        .map(|(title, step)| (title, step.as_str().unwrap_or_default().to_owned()))
        .collect();
    let expected: Vec<_> = expected
        .iter()
        .map(|(title, step)| (*title, (*step).to_owned()))
        .collect();
    assert_eq!(steps, expected);
}

#[test]
fn a_page_that_talks_to_its_site_is_never_closed() {
    let talks = Site::start(&[
        ("/socket", Page(SOCKET)),
        ("/stream", Page(NEWS)),
        ("/waiting", Page(WAITING)),
        ("/slow", Page(ANSWER)),
        ("/news", News),
        ("/silence", Silence),
        ("/held", HeldPage("done")),
    ]);
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&DELAYS);
    for path in ["/socket", "/stream"] {
        browser.open_tab(&talks.url(path)).until("window.isOpen");
    }
    browser.open_tab(&talks.url("/waiting"));
    browser.open_tab(&talks.url("/slow")).click("#press");
    hide_until_others_close(&browser, &site);
    let expected = [
        ("Socket", "suspended"),
        ("News", "suspended"),
        ("Waiting", "awake"),
        ("Slow", "awake"),
    ];
    assert_steps(&browser, &expected);
    talks.mend(true);
    // Once answered, it can stop, but it is the only one to have the answer.
    browser.until(&format!("{} === 'suspended'", step("Slow")));
    thread::sleep(Duration::from_secs(3));
    assert_steps(&browser, &[("Slow", "suspended")]);
    select(&browser, "Slow");
    assert_eq!(
        browser.page(&talks.url("/slow")).eval("window.isDone"),
        true
    );
    browser.close();
}

#[test]
fn a_page_that_calls_the_user_is_never_closed() {
    let calls = Site::start(&[
        ("/title", Page(TITLE)),
        ("/shares", Page(SHARES)),
        ("/file", SlowFile),
        (
            "/download",
            Page("<title>Download</title><a href=/file id=press>x</a>"),
        ),
    ]);
    let asks = Site::start(&[("/notifies", Page(NOTIFIES))]);
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&DELAYS);
    browser.open(&asks.url("/notifies")).click("#ask");
    browser.until("S.question?.permission === 'notifications'");
    let question = browser.get("S.question.id");
    let answer = json!({ "id": question, "allow": true, "remember": true });
    browser.send("answer-permission", answer);
    browser.until("S.page.title === 'granted'");
    browser.open_tab(&calls.url("/download")).click("#press");
    browser.until("S.downloads.length === 1");
    browser.open_tab(&calls.url("/shares")).click("#press");
    browser.open_tab(&calls.url("/title"));
    let title = browser.get("S.page.tab");
    // The title of a page that has just arrived does not count.
    thread::sleep(Duration::from_secs(6));
    hide_until_others_close(&browser, &site);
    let expected = [
        ("granted", "light"),
        ("Download", "awake"),
        ("Shares", "awake"),
    ];
    assert_steps(&browser, &expected);
    let step = format!("S.tabs.list.find((tab) => tab.id === {title}).sleep");
    assert_eq!(browser.get(&step), "suspended");
    browser.close_anyway();
}

#[test]
fn nothing_is_closed_while_the_computer_is_offline() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&DELAYS);
    let page = browser.open_tab(&site.url("/tall"));
    let offline =
        json!({ "offline": true, "latency": 0, "downloadThroughput": -1, "uploadThroughput": -1 });
    page.call("Network.emulateNetworkConditions", offline);
    page.until("!navigator.onLine");
    hide_until_others_close(&browser, &site);
    assert_steps(&browser, &[("Tall", "suspended")]);
    browser.close();
}
