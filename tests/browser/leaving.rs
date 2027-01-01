//! Closing Brume with a text that was started asks first. A text that is gone asks nothing, and a page that does not
//! answer may hold one.

use std::time::{Duration, Instant};

use serde_json::json;

use crate::{
    harness::{Browser, devtools::Page, profile::Profile},
    https::untrusted,
    proxy::Proxy,
    server::{Answer, Site},
};

const FORM: &str = "<title>Form</title><form action='/sent'><textarea name='text'></textarea><button>Send</button></form>
    <div contenteditable id='letter' style='min-height: 60px'></div>";

fn site() -> Site {
    Site::start(&[
        ("/form", Answer::Page(FORM)),
        ("/sent", Answer::Page("<title>Sent</title>sent")),
    ])
}

fn write<'a>(browser: &'a Browser, site: &Site, field: &str) -> Page<'a> {
    write_at(browser, &site.url("/form"), field)
}

fn write_at<'a>(browser: &'a Browser, address: &str, field: &str) -> Page<'a> {
    let page = browser.open(address);
    page.click(field);
    page.type_text("a long letter");
    page.until(&format!(
        "(document.querySelector('{field}').value ?? document.querySelector('{field}').textContent) === 'a long letter'"
    ));
    page
}

#[test]
fn a_text_that_was_started_is_not_lost_without_a_question() {
    let site = site();
    let profile = Profile::new("", json!({}));
    for (options, field) in [
        (&["--web"][..], "textarea"),
        (&["--web"], "#letter"),
        (&["--native"], "textarea"),
    ] {
        let browser = profile.start_with(options);
        write(&browser, &site, field);
        browser.post("window", json!({ "action": "close" }));
        browser.until("S.question?.kind === 'leaving'");
        assert_eq!(
            browser.get("S.question"),
            json!({ "kind": "leaving", "count": 0, "texts": 1 })
        );
        browser.send("answer-leaving", json!({ "leave": false }));
        browser.until("!S.question");
        // Another site in another tab is counted too.
        let other = browser.open_tab(&site.url_of("localhost", "/form"));
        other.click("textarea");
        other.type_text("x");
        other.until("document.querySelector('textarea').value === 'x'");
        browser.post("window", json!({ "action": "close" }));
        browser.until("S.question?.texts === 2");
        browser.close_anyway();
    }
}

#[test]
fn a_text_that_was_sent_or_erased_asks_nothing() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    write(&browser, &site, "textarea").click("button");
    browser.until("S.page?.url?.includes('/sent') && S.page.painted");
    let page = browser.open_tab(&site.url("/form"));
    page.click("textarea");
    page.type_text("x");
    page.until("document.querySelector('textarea').value === 'x'");
    page.call(
        "Input.dispatchKeyEvent",
        json!({ "type": "keyDown", "key": "Backspace", "code": "Backspace", "windowsVirtualKeyCode": 8, "commands": ["deleteBackward"] }),
    );
    page.until("document.querySelector('textarea').value === ''");
    browser.close();
}

/// On a slow computer, the window can be closed before Brume heard that a text was started.
#[test]
fn what_was_just_typed_is_not_lost_either() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/form"));
    page.click("textarea");
    let busy = "const end = Date.now() + 400; while (Date.now() < end);";
    browser
        .blocker()
        .eval(&format!("setTimeout(() => {{ {busy} }}); 0"));
    page.type_text("x");
    browser.close_with_a_text();
}

/// Many editors refuse the change that the engine would make, and write the text themselves.
#[test]
fn a_text_that_the_page_writes_itself_is_not_lost_either() {
    const EDITOR: &str = "<title>Editor</title><div contenteditable id=letter style='min-height: 60px'><p><br></p></div>
        <p>Write here</p><script>
          const write = (event, text) => {
            event.preventDefault();
            letter.firstElementChild.append(text);
          };
          letter.addEventListener('beforeinput', (event) => write(event, event.data));
          letter.addEventListener('dragover', (event) => event.preventDefault());
          letter.addEventListener('drop', (event) => write(event, event.dataTransfer.getData('text/plain')));
        </script>";
    let site = Site::start(&[("/editor", Answer::Page(EDITOR))]);
    let profile = Profile::new("", json!({}));
    for (is_dropped, is_erased) in [(false, false), (true, false), (true, true)] {
        let browser = profile.start();
        let page = browser.open(&site.url("/editor"));
        if is_dropped {
            for kind in ["dragEnter", "dragOver", "drop"] {
                let items = json!([{ "mimeType": "text/plain", "data": "a letter" }]);
                page.call(
                    "Input.dispatchDragEvent",
                    json!({ "type": kind, "x": 60, "y": 30, "data": { "items": items, "dragOperationsMask": 1 } }),
                );
            }
        } else {
            page.click("#letter");
            page.type_text("a letter");
        }
        page.until("letter.textContent === 'a letter'");
        if is_erased {
            // The page sent it, and empties its field.
            page.eval("letter.firstElementChild.textContent = ''");
            browser.close();
        } else {
            browser.close_with_a_text();
        }
    }
}

/// The user closes the window twice, then chooses to stay: the pages that are still being asked do not close it.
#[test]
fn the_choice_to_stay_is_kept() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = write(&browser, &site, "textarea");
    page.eval("setTimeout(() => { for (;;); }, 50); 0");
    std::thread::sleep(Duration::from_millis(300));
    browser.post("window", json!({ "action": "close" }));
    browser.until("S.question?.kind === 'leaving'");
    browser.post("window", json!({ "action": "close" }));
    // The time to be asked, but not to give up the answer.
    std::thread::sleep(Duration::from_millis(300));
    browser.send("answer-leaving", json!({ "leave": false }));
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(browser.get("S.question"), json!(null));
    browser.close_with_a_text();
}

/// The window of an extension is not a tab, and a tab can be gone when its word comes.
#[test]
fn the_word_of_an_unknown_tab_is_not_kept() {
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser
        .blocker()
        .eval("post('worked', { tab: 987654, frame: 0, isWritten: true }); 0");
    std::thread::sleep(Duration::from_secs(1));
    browser.close();
}

/// Nothing was written there: the page can only make the window wait a little.
#[test]
fn a_page_that_does_not_answer_is_left_without_a_text() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/form"));
    page.eval("setTimeout(() => { for (;;); }, 50); 0");
    std::thread::sleep(Duration::from_millis(300));
    browser.close();
}

/// Nobody can write there, so nothing is asked.
#[test]
fn a_page_that_cannot_be_asked_does_not_hold_the_window() {
    let site = Site::start(&[("/picture", Answer::Image)]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/picture"));
    browser.close();
    let browser = profile.start();
    browser.send("navigate", json!({ "input": "http://127.0.0.1:9/" }));
    browser.until("S.page.problem");
    browser.close();
}

#[test]
fn a_page_that_does_not_answer_may_hold_a_text() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = write(&browser, &site, "textarea");
    page.eval("setTimeout(() => { for (;;); }, 50); 0");
    std::thread::sleep(Duration::from_millis(300));
    let start = Instant::now();
    // The question comes, and the page cannot keep the window open against the user.
    browser.close_with_a_text();
    assert!(start.elapsed() < Duration::from_secs(15));
}

/// The first start opens pages before its lists are there, and they change every day: the extension then starts again.
#[test]
fn a_page_opened_before_the_lists_is_still_watched() {
    let site = site();
    let service = Site::start_secure(
        &[(
            "/easylist/easylist.txt",
            Answer::Reply("200 OK", "[Adblock Plus 2.0]\n! Title: test\n||new.test^"),
        )],
        untrusted(),
    );
    let proxy = Proxy::start(&[
        ("easylist.to", 443, service.address()),
        ("form.localhost", site.address().port(), site.address()),
    ]);
    let address = site.url_of("form.localhost", "/form");
    // Written before the lists, after them, or never.
    for (when, asks) in [("before", true), ("after", true), ("never", false)] {
        let profile = Profile::new("", proxy.settings());
        let browser = profile.start();
        let page = if when == "before" {
            write_at(&browser, &address, "textarea")
        } else {
            browser.open(&address)
        };
        browser.blocker().call(
            "Security.setIgnoreCertificateErrors",
            json!({ "ignore": true }),
        );
        let former = browser.get("S.blocker");
        browser.send("update-filters", json!({}));
        browser.until(&format!(
            "JSON.stringify(S.blocker) !== {:?} && !S.blocker.updating",
            former.to_string()
        ));
        std::thread::sleep(Duration::from_secs(2));
        if when == "after" {
            page.click("textarea");
            page.type_text("a long letter");
            page.until("document.querySelector('textarea').value === 'a long letter'");
        }
        assert!(
            browser.get("S.blocker.filters").as_u64() > Some(1),
            "{when}"
        );
        // The end checks that no test received the real lists: this one is invented too.
        let lists = profile.data().join("blocker").join("lists");
        std::fs::remove_file(lists.join("easylist")).unwrap();
        if asks {
            browser.close_with_a_text();
        } else {
            browser.close();
        }
    }
}
