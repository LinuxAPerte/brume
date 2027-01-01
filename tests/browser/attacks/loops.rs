//! A page that asks without end. The user must always be able to leave it.

use std::{thread, time::Duration};

use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_ESCAPE, VK_L, VK_RETURN};

use crate::{
    harness::{
        Browser,
        profile::{Profile, devices},
    },
    server::{Answer::*, Site},
};

/// Closes the page as a user would, and opens another one.
fn leave(browser: &Browser, calm: &str) {
    browser.run("new-tab");
    browser.until("S.page.kind !== 'page'");
    browser.open(calm);
    browser.until("S.page.title === 'Calm'");
}

#[test]
fn one_click_opens_one_window() {
    const HUNDRED: &str = "<title>Hundred</title><body><button id=go>x</button><script>
        setInterval(() => window.open('/w?alone'), 100);
        go.onclick = () => {
          for (let index = 0; index < 25; index++) {
            window.open('/w?open' + index);
            const link = Object.assign(document.createElement('a'), { href: '/w?link' + index, target: '_blank' });
            document.body.append(link);
            link.click();
            link.dispatchEvent(new MouseEvent('click', { ctrlKey: true, bubbles: true, cancelable: true }));
            const form = Object.assign(document.createElement('form'), { action: '/w', target: '_blank' });
            document.body.append(form);
            form.submit();
          }
        };
        </script>";
    let site = Site::start(&[
        ("/hundred", Page(HUNDRED)),
        ("/w", Page("<title>W</title>")),
        ("/calm", Page("<title>Calm</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/hundred"));
    thread::sleep(Duration::from_secs(1));
    assert_eq!(browser.get("S.tabs.list.length"), 1);
    page.click("#go");
    thread::sleep(Duration::from_secs(2));
    let count = browser.get("S.tabs.list.length").as_u64().unwrap();
    println!("tabs after one click: {count}");
    leave(&browser, &site.url("/calm"));
    browser.close();
    assert!(count <= 2, "{count} tabs");
}

#[test]
fn a_page_that_asks_again_and_again_can_be_left() {
    const ASKER: &str = "<title>Asker</title><script>
        const again = async (ask) => { for (;;) { try { await ask(); } catch {} await new Promise((done) => setTimeout(done, 20)); } };
        again(() => Notification.requestPermission());
        again(() => navigator.mediaDevices.getUserMedia({ video: true }));
        again(() => navigator.mediaDevices.getUserMedia({ audio: true }));
        again(() => navigator.clipboard.readText());
        again(() => new Promise((done) => navigator.geolocation.getCurrentPosition(done, done)));
        setInterval(() => { location.href = 'mailto:a@b.test'; }, 50);
        </script>";
    let site = Site::start(&[
        ("/asker", Page(ASKER)),
        ("/calm", Page("<title>Calm</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(devices());
    browser.open(&site.url("/asker"));
    let mut asked = Vec::new();
    // Closed without an answer, over and over.
    for _ in 0..25 {
        thread::sleep(Duration::from_millis(200));
        let question =
            browser.get("S.question && [S.question.id, S.question.permission ?? S.question.kind]");
        if question.is_null() {
            continue;
        }
        asked.push(question[1].as_str().unwrap().to_owned());
        if question[1] == "outside" {
            browser.send(
                "answer-outside",
                json!({ "id": question[0], "accept": false }),
            );
        } else {
            browser.send("dismiss-permission", json!({ "id": question[0] }));
        }
    }
    println!("asked {} times in 5 seconds: {asked:?}", asked.len());
    // Refused once, a site does not ask again.
    let mut refused = Vec::new();
    for _ in 0..25 {
        thread::sleep(Duration::from_millis(200));
        let question = browser.get("S.question && [S.question.id, S.question.permission]");
        if question.is_null() {
            continue;
        }
        refused.push(question[1].clone());
        browser.send(
            "answer-permission",
            json!({ "id": question[0], "allow": false, "remember": false }),
        );
    }
    println!("refused: {refused:?}");
    leave(&browser, &site.url("/calm"));
    browser.close();
    let links = asked.iter().filter(|kind| *kind == "outside").count();
    assert!(
        links <= 1,
        "{links} questions for another application, without a click"
    );
    assert!(refused.len() <= 5, "{refused:?}");
}

#[test]
fn a_page_that_prints_without_end_can_be_left() {
    const PRINTER: &str = "<title>Printer</title><h1>x</h1><script>fetch('/ready'); setInterval(() => print(), 30)</script>";
    let site = Site::start(&[
        ("/printer", Page(PRINTER)),
        ("/ready", Page("")),
        ("/calm", Page("<title>Calm</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.send("navigate", json!({ "input": site.url("/printer") }));
    thread::sleep(Duration::from_secs(3));
    println!("windows of the engine: {}", browser.windows_of_the_engine());
    println!(
        "{}",
        browser.get("[S.page.title, S.page.url, S.question, S.window]")
    );
    leave(&browser, &site.url("/calm"));
    let printer = browser.get("S.tabs.list.find((tab) => tab.title !== 'Calm').id");
    browser.send("close-tab", json!({ "id": printer }));
    browser.until("S.tabs.list.length === 1 && S.page.title === 'Calm'");
    println!(
        "windows of the engine at the end: {}",
        browser.windows_of_the_engine()
    );
    browser.close();
}

/// Asks for the camera as soon as the question before is over.
const CAMERA: &str = "<title>Camera</title><script>
    (async () => { for (;;) { try { await navigator.mediaDevices.getUserMedia({ video: true }); } catch {} await new Promise((done) => setTimeout(done, 20)); } })();
    </script>";

#[test]
fn a_question_that_comes_back_does_not_take_the_address_bar() {
    let site = Site::start(&[
        ("/camera", Page(CAMERA)),
        ("/calm", Page("<title>Calm</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(devices());
    browser.open(&site.url("/camera"));
    browser.until("S.question?.permission === 'camera'");
    thread::sleep(Duration::from_millis(500));
    // As a user does: the question is closed, it comes back, and another address is typed.
    browser.hold(&[], VK_ESCAPE, || thread::sleep(Duration::from_millis(300)));
    browser.hold(&[VK_CONTROL], VK_L, || {
        thread::sleep(Duration::from_millis(300))
    });
    browser.type_keys(site.url("/calm").trim_start_matches("http://"));
    let typed = browser
        .get("[document.activeElement?.id, document.activeElement?.value, S.question?.permission]");
    browser.hold(&[], VK_RETURN, || thread::sleep(Duration::from_millis(300)));
    thread::sleep(Duration::from_secs(1));
    let title = browser.get("S.page.title");
    println!("typed {typed}, then {title}");
    browser.close();
    assert_eq!(title, "Calm", "{typed}");
}

#[test]
fn a_question_closed_five_times_does_not_come_back() {
    let site = Site::start(&[("/camera", Page(CAMERA))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(devices());
    browser.open(&site.url("/camera"));
    browser.until("S.question?.permission === 'camera'");
    let mut closed = 0;
    for _ in 0..12 {
        let id = browser.get("S.question?.id ?? null");
        if !id.is_null() {
            browser.send("dismiss-permission", json!({ "id": id }));
            closed += 1;
        }
        thread::sleep(Duration::from_millis(400));
    }
    println!("closed {closed} times");
    browser.close();
    assert!(closed <= 5, "the question came back {closed} times");
}
