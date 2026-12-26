//! What a page asks must be answered by the user: not by a click or a key that was already on its way, not when the
//! interface is not there, and never under the name of another site.

use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{Answer::Page, Site},
};

/// Asks at once, without a click.
const ASKS: &str = "<title>L</title><script>
    navigator.geolocation.getCurrentPosition(
      ({ coords }) => { document.title = 'at ' + coords.latitude },
      (error) => { document.title = 'error ' + error.code },
    )</script>";
const ALLOW: &str = ".prompt [data-gives]";

/// The page asks for the place of the user, and the button that allows is on the screen.
fn asked(browser: &Browser, address: &str) {
    browser.send("navigate", json!({ "input": address }));
    if browser.is_native() {
        browser.until("S.question?.permission === 'location'");
        wait_until("the button", || browser.has_part("Accept"));
    } else {
        browser.until(&format!(
            "S.question?.permission === 'location' && document.querySelector('{ALLOW}')"
        ));
    }
    // Replaces the location service of Windows, which asks Microsoft.
    browser.page(address).call(
        "Emulation.setGeolocationOverride",
        json!({ "latitude": 48, "longitude": 2, "accuracy": 5 }),
    );
}

#[test]
fn a_click_on_its_way_does_not_allow() {
    let site = Site::start(&[("/", Page(ASKS))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    asked(&browser, &site.url("/"));
    for pause in [50, 50, 50, 50, 700, 700, 1800] {
        thread::sleep(Duration::from_millis(pause));
        if browser.is_native() {
            browser.click_again_on_part("Accept");
        } else {
            browser.interface().click(ALLOW);
        }
        let state = browser.get("[S.question?.permission, S.page.title]");
        assert_eq!(state, json!(["location", "L"]), "after {pause} ms");
    }
    if browser.is_native() {
        // The last click came too early: the button waits longer.
        thread::sleep(Duration::from_millis(1500));
        browser.allow_part("Accept");
    } else {
        browser.interface().allow(ALLOW);
    }
    browser.until("S.page.title === 'at 48' && !S.question");
    browser.close();
}

#[test]
fn a_key_on_its_way_does_not_allow() {
    let site = Site::start(&[("/", Page(ASKS))]);
    let profile = Profile::new("", json!({}));
    // `native/tests/guard.rs` and `tests/linux/giving.rs` try the keys in the drawn bars.
    let browser = profile.start_with(&["--web"]);
    asked(&browser, &site.url("/"));
    let interface = browser.interface();
    interface.call(
        "Emulation.setFocusEmulationEnabled",
        json!({ "enabled": true }),
    );
    interface.eval(&format!("document.querySelector('{ALLOW}').focus()"));
    interface.enter(false);
    // Held down for longer than any delay.
    for _ in 0..40 {
        interface.enter(true);
        thread::sleep(Duration::from_millis(50));
    }
    let state = browser.get("[S.question?.permission, S.page.title]");
    assert_eq!(state, json!(["location", "L"]));

    thread::sleep(Duration::from_secs(2));
    interface.enter(false);
    browser.until("S.page.title === 'at 48' && !S.question");
    browser.close();
}

#[test]
fn a_question_that_comes_before_the_interface_is_shown_by_it() {
    let site = Site::start(&[("/", Page(ASKS))]);
    let address = site.url("/");
    let profile = Profile::new("", json!({}));
    let shown =
        format!("S.question?.permission === 'location' && document.querySelector('{ALLOW}')");
    // The drawn bars do not wait for a page.
    let options = ["--web", &address];
    for _ in 0..3 {
        let browser = profile.start_with(&options);
        browser.until(&shown);
        browser.close();
    }

    // The next interface has a question before its first drawing.
    let browser = profile.start_with(&options);
    browser.until(&shown);
    browser.crash_interface();
    browser.until(&shown);
    browser.until("document.querySelector('.toolbar')");
    browser.close();
}

/// The same computer has two names, which are two sites for the engine.
const FRAMES: &str = "<!doctype html><title>F</title><body><script>
    for (const [host, path] of [['localhost', '/other'], ['localhost', '/nested'], ['localhost', '/written'], ['127.0.0.1', '/own']]) {
      const frame = document.createElement('iframe');
      frame.src = `http://${host}:${location.port}${path}`;
      document.body.append(frame);
    }</script>";
const OTHER: &str = "<!doctype html><script>
    const answers = [alert('a'), confirm('b'), prompt('Your password?')];
    fetch('/other-ended?' + answers.join());</script>";
/// A frame without an address, made by the first one, belongs to it.
const NESTED: &str = "<!doctype html><body><script>
    const inner = document.createElement('iframe');
    document.body.append(inner);
    fetch('/nested-ended?' + inner.contentWindow.prompt('Your password?'));</script>";
const WRITTEN: &str = "<!doctype html><body><script>
    const inner = document.createElement('iframe');
    inner.srcdoc = `<script>parent.fetch('/written-ended?' + prompt('Your password?'))<\\/script>`;
    document.body.append(inner);</script>";
/// Waits for the user, since it belongs to the page.
const OWN: &str = "<!doctype html><script>
    setTimeout(() => fetch('/own-ended?' + prompt('Your name?')), 1000);</script>";

#[test]
fn a_frame_of_another_site_asks_nothing_under_the_name_of_the_page() {
    let site = Site::start(&[
        ("/", Page(FRAMES)),
        ("/other", Page(OTHER)),
        ("/nested", Page(NESTED)),
        ("/written", Page(WRITTEN)),
        ("/own", Page(OWN)),
        ("/other-ended", Page("")),
        ("/nested-ended", Page("")),
        ("/written-ended", Page("")),
        ("/own-ended", Page("")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.post("navigate", json!({ "input": site.url("/") }));
    let expected = [
        "/other-ended?,false,",
        "/nested-ended?null",
        "/written-ended?null",
    ];
    wait_until("the frames of the other site get a refusal", || {
        site.asked("localhost", &expected).len() == expected.len()
    });
    browser.until("S.question?.message === 'Your name?'");
    assert_eq!(browser.get("S.question.origin"), site.url(""));
    browser.send(
        "answer-dialog",
        json!({ "accept": true, "text": "Ada", "silence": false }),
    );
    wait_until("the answer", || site.count("/own-ended?Ada") == 1);
    browser.close();
}
