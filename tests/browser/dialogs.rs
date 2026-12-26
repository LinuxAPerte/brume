//! The boxes opened by the scripts of the pages.

use std::{thread, time::Duration};

use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_W};

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{Answer::*, Site},
};

/// The scripts wait a little: the click would otherwise only end with the answer.
const QUESTIONS: &str = "<title>Q</title>
    <button id=confirm onclick=\"setTimeout(() => { document.title = 'confirm ' + confirm('Sure?') })\">c</button>
    <button id=late onclick=\"setTimeout(() => confirm('Late?'), 1000)\">l</button>
    <button id=prompt onclick=\"setTimeout(() => { document.title = 'prompt ' + prompt('Name?', 'Ada') })\">p</button>
    <button id=many onclick=\"setTimeout(() => { alert(1); alert(2); alert(3); alert(4); document.title = 'end' })\">a</button>";

const UNSAVED: &str = "<title>U</title><input id=text><a id=link href=/b>b</a>
    <script>onbeforeunload = (event) => event.preventDefault()</script>";

fn answer(browser: &Browser, accept: bool, text: &str, silence: bool) {
    browser.until("S.question");
    browser.send(
        "answer-dialog",
        json!({ "accept": accept, "text": text, "silence": silence }),
    );
}

#[test]
fn pages_can_ask_questions() {
    let site = Site::start(&[
        ("/q", Page(QUESTIONS)),
        ("/held", HeldPage("<title>Held</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/q"));

    page.click("#confirm");
    browser.until("S.question");
    let question = browser.get("S.question");
    assert_eq!(question["dialog"], "confirm");
    assert_eq!(question["message"], "Sure?");
    assert_eq!(question["origin"], site.url(""));
    // The second click of a fast hand was for the question before this one.
    let late = question["id"].as_u64().unwrap() - 1;
    let second = json!({ "id": late, "accept": false, "text": "", "silence": false });
    browser.send("answer-dialog", second);
    assert_eq!(browser.get("S.question.id"), question["id"]);
    let own = json!({ "id": question["id"], "accept": true, "text": "", "silence": false });
    browser.send("answer-dialog", own);
    browser.until("S.page.title === 'confirm true'");
    page.click("#confirm");
    answer(&browser, false, "", false);
    browser.until("S.page.title === 'confirm false'");

    page.click("#prompt");
    browser.until("S.question?.dialog === 'prompt' && S.question.text === 'Ada'");
    answer(&browser, true, "Zoé", false);
    browser.until("S.page.title === 'prompt Zoé'");
    page.click("#prompt");
    answer(&browser, false, "", false);
    browser.until("S.page.title === 'prompt null'");

    // The page can still ask while another site is on its way.
    page.click("#late");
    let held = site.url_of("localhost", "/held");
    browser.send("navigate", json!({ "input": held }));
    browser.until("S.page.loading");
    browser.until("S.question");
    site.mend(true);
    browser.until("S.page.title === 'Held' && !S.question");
    let page = browser.open(&site.url("/q"));

    page.click("#many");
    browser.until("S.question?.message === '1'");
    answer(&browser, true, "", false);
    browser.until("S.question?.message === '2' && S.question.canSilence");
    answer(&browser, true, "", true);
    browser.until("S.page.title === 'end' && !S.question");
    browser.close();
}

#[test]
fn unsaved_changes_are_not_lost() {
    let site = Site::start(&[("/u", Page(UNSAVED)), ("/b", Page("<title>B</title>"))]);
    let (unsaved, b) = (site.url("/u"), site.url("/b"));
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&unsaved);
    page.click("#text");
    page.type_text("draft");

    let asked = "S.question?.dialog === 'leave'";
    let stay = || {
        browser.until(asked);
        answer(&browser, false, "", false);
        browser.loaded(&unsaved);
        assert_eq!(page.eval("document.querySelector('#text').value"), "draft");
    };
    browser.send("navigate", json!({ "input": b }));
    stay();
    page.eval("setTimeout(() => document.querySelector('#link').click()) && 0");
    stay();
    browser.run("close-tab");
    stay();
    assert_eq!(browser.get("S.tabs.list.length"), 1);

    // A tab in the background comes forward to ask.
    browser.open_tab(&b);
    let id = browser.get("S.tabs.list[0].id");
    browser.send("close-tab", json!({ "id": id }));
    browser.until(&format!("{asked} && S.tabs.active === {id}"));
    answer(&browser, true, "", false);
    browser.until("S.tabs.list.length === 1 && S.page.title === 'B'");
    browser.close();
}

#[test]
fn a_key_that_stays_down_closes_one_tab() {
    let site = Site::start(&[("/u", Page(UNSAVED)), ("/b", Page("<title>B</title>"))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    for _ in 0..3 {
        browser.open_tab(&site.url("/b"));
    }
    let page = browser.open_tab(&site.url("/u"));
    page.click("#text");
    page.type_text("draft");
    let ctrl = &[VK_CONTROL];
    let time = Duration::from_millis(700);
    browser.hold_long(ctrl, VK_W, time);
    browser.until("S.question?.dialog === 'leave' && S.tabs.list.length === 5");
    answer(&browser, true, "", false);
    browser.until("S.tabs.list.length === 4 && S.page.title === 'B'");
    browser.hold_long(ctrl, VK_W, time);
    browser.until("S.tabs.list.length === 3");
    browser.close();
}

#[test]
fn a_page_cannot_trap_the_user() {
    const TRAP: &str = "<title>T</title><script>alert('Stay'); location.reload()</script>";
    let site = Site::start(&[("/a", Page("<title>A</title>")), ("/trap", Page(TRAP))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let use_other_tab = || {
        if browser.is_native() {
            let other = browser.get("S.tabs.list.find((tab) => tab.id !== S.tabs.active).id");
            browser.click_on_part(&format!("Tab({other})"));
        } else {
            browser.interface().click(".tab:not(.is-active)");
        }
    };
    let trap = |new_tab: bool| {
        let command = json!({ "input": site.url("/trap"), "newTab": new_tab });
        browser.send("navigate", command);
        browser.until("S.question?.message === 'Stay'");
    };
    browser.open(&site.url("/a"));

    trap(true);
    use_other_tab();
    browser.until("S.page.title === 'A' && !S.question");
    use_other_tab();
    browser.until("S.question");
    if browser.is_native() {
        let active = browser.get("S.tabs.active");
        browser.click_on_part(&format!("CloseTab({active})"));
    } else {
        browser.interface().click(".tab.is-active .tab-close");
    }
    browser.until("S.tabs.list.length === 1 && !S.question");

    // The page loads itself again after each message: it still counts as the same page.
    trap(false);
    assert_eq!(browser.get("S.question.canSilence"), false);
    answer(&browser, true, "", false);
    browser.until("S.question?.canSilence");
    answer(&browser, true, "", true);
    let before = site.count("/trap");
    wait_until("the page loads itself in peace", || {
        site.count("/trap") > before + 3
    });
    assert_eq!(browser.get("S.question"), json!(null));

    trap(true);
    if browser.is_native() {
        browser.click_on_part("Address");
    } else {
        browser.interface().click("#address-field");
    }
    browser.open(&site.url("/a"));
    assert_eq!(browser.get("S.question"), json!(null));
    browser.close();
}

#[test]
fn an_endless_text_does_not_reach_the_interface() {
    const LONG: &str = "<title>L</title><button id=ask onclick=\"setTimeout(() => {
        const answer = prompt('Name?', 'x'.repeat(3_000_000));
        document.title = 'answer ' + answer.length })\">a</button>";
    let site = Site::start(&[("/l", Page(LONG))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/l")).click("#ask");
    browser.until("S.question?.text.length < 20_000");
    // Accepted as it is, the page receives all of it.
    let shown = browser.get("S.question.text");
    answer(&browser, true, shown.as_str().unwrap(), false);
    browser.until("S.page.title === 'answer 3000000'");
    browser.close();
}

#[test]
fn a_question_leaves_with_its_engine() {
    let site = Site::start(&[("/u", Page(UNSAVED))]);
    let profile = Profile::new("", json!({}));
    let mut browser = profile.start();
    let ask = |browser: &Browser| {
        let page = browser.loaded(&site.url("/u"));
        page.click("#text");
        page.type_text("draft");
        browser.run("close-tab");
        browser.until("S.question?.dialog === 'leave' && S.tabs.list.length === 2");
    };
    browser.open_tab(&site.url("/u"));
    ask(&browser);
    browser.crash_engine();
    browser.wait_for_new_engine();
    ask(&browser);
    answer(&browser, true, "", false);
    browser.until("S.tabs.list.length === 1");
    browser.close();
}

#[test]
fn a_question_left_for_another_address_does_not_count_for_its_page() {
    let site = Site::start(&[("/u", Page(UNSAVED)), ("/v", Page(UNSAVED))]);
    let (first, second) = (site.url("/u"), site.url("/v"));
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open_tab(&first).click("#text");
    browser.run("close-tab");
    browser.until("S.question?.dialog === 'leave'");
    // The engine can ignore an address that comes with the end of the question.
    wait_until("the page is asked again", || {
        browser.send("navigate", json!({ "input": second }));
        thread::sleep(Duration::from_secs(1));
        browser.get("S.question?.dialog ?? ''") == "leave"
    });
    answer(&browser, true, "", false);
    browser.loaded(&second).click("#text");
    browser.run("close-tab");
    browser.until("S.question?.dialog === 'leave' && S.tabs.list.length === 2");
    browser.close();
}

#[test]
fn a_page_that_slept_can_ask_to_stay() {
    // Like most editors: nothing to lose until something is typed.
    const EDITOR: &str = "<title>Editor</title>
        <input id=text oninput='onbeforeunload = (event) => event.preventDefault()'>";
    let site = Site::start(&[
        ("/before", Page("<title>Before</title>")),
        ("/editor", Page(EDITOR)),
        ("/b", Page("<title>B</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--sleep-after", "1,2"]);
    browser.open(&site.url("/before"));
    browser.open(&site.url("/editor"));
    let id = browser.get("S.tabs.active");
    browser.open_tab(&site.url("/b"));
    browser.until("S.tabs.list[0].sleep === 'closed'");
    browser.send("select-tab", json!({ "id": id }));
    let page = browser.loaded(&site.url("/editor"));
    page.click("#text");
    page.type_text("draft");
    browser.until("S.page.canGoBack");

    browser.run("back");
    browser.until("S.question?.dialog === 'leave'");
    answer(&browser, false, "", false);
    browser.loaded(&site.url("/editor"));
    assert_eq!(page.eval("document.querySelector('#text').value"), "draft");
    // The answer was for this page only: the tab can still close.
    browser.run("back");
    answer(&browser, true, "", false);
    browser.loaded(&site.url("/before"));
    browser.until("S.page.canGoForward && S.tabs.list.length === 2");
    browser.run("close-tab");
    browser.until("S.tabs.list.length === 1");
    browser.close();
}
