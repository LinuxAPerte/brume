use serde_json::json;

use crate::{
    harness::{
        Browser,
        profile::{Profile, devices},
    },
    server::{Answer::*, Site},
};

const NOTIFICATIONS: &str = "<title>N</title><button id=ask onclick=\"
    Notification.requestPermission().then((answer) => { document.title = answer })\">x</button>";

const CAMERA: &str = "<title>C</title><button id=ask onclick=\"
    navigator.mediaDevices.getUserMedia({ video: true }).then(
      () => { document.title = 'granted' },
      (error) => { document.title = error.name },
    )\">x</button>";

const MICROPHONE: &str = "<title>M</title><button id=ask onclick=\"
    navigator.mediaDevices.getUserMedia({ audio: true }).then(
      () => { document.title = 'granted' },
      (error) => { document.title = error.name },
    )\">x</button>";

const LOCATION: &str = "<title>L</title><button id=ask onclick=\"
    navigator.geolocation.getCurrentPosition(
      ({ coords }) => { document.title = 'at ' + coords.latitude },
      (error) => { document.title = 'error ' + error.code },
    )\">x</button>";

/// Clicks, answers the question that follows and checks what the page receives.
fn ask(browser: &Browser, url: &str, permission: &str, allow: bool, remember: bool, result: &str) {
    browser.open(url).click("#ask");
    browser.until(&format!("S.question?.permission === '{permission}'"));
    let id = browser.get("S.question.id");
    browser.send(
        "answer-permission",
        json!({ "id": id, "allow": allow, "remember": remember }),
    );
    browser.until(&format!("S.page.title === '{result}' && !S.question"));
}

/// Clicks and checks that the page is answered without any question.
fn answered(browser: &Browser, url: &str, result: &str) {
    browser.open(url).click("#ask");
    browser.until(&format!("S.question || S.page.title === '{result}'"));
    assert_eq!(browser.get("S.question"), json!(null));
}

#[test]
fn answers_are_remembered_when_asked() {
    let site = Site::start(&[
        ("/n", Page(NOTIFICATIONS)),
        ("/c", Page(CAMERA)),
        ("/m", Page(MICROPHONE)),
    ]);
    let (notifications, camera) = (site.url("/n"), site.url("/c"));
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(devices());
    ask(
        &browser,
        &notifications,
        "notifications",
        true,
        true,
        "granted",
    );
    answered(&browser, &notifications, "granted");
    ask(&browser, &camera, "camera", false, false, "NotAllowedError");
    answered(&browser, &camera, "NotAllowedError");
    browser.close();

    let browser = profile.start_with(devices());
    answered(&browser, &notifications, "granted");
    // This answer was only given for the session.
    ask(&browser, &camera, "camera", false, true, "NotAllowedError");
    // One answer does not count for the other device.
    let microphone = site.url("/m");
    ask(
        &browser,
        &microphone,
        "microphone",
        false,
        true,
        "NotAllowedError",
    );
    answered(&browser, &microphone, "NotAllowedError");
    browser.send(
        "set-permission",
        json!({ "origin": site.url(""), "permission": "notifications", "allow": false }),
    );
    answered(&browser, &notifications, "denied");
    browser.close();
}

#[test]
fn a_page_never_knows_the_location_without_an_answer() {
    let site = Site::start(&[("/l", Page(LOCATION))]);
    let url = site.url("/l");
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    // Replaces the location service of Windows, which asks Microsoft.
    browser.open(&url).call(
        "Emulation.setGeolocationOverride",
        json!({ "latitude": 48, "longitude": 2, "accuracy": 5 }),
    );
    ask(&browser, &url, "location", false, false, "error 1");
    let forget = json!({ "origin": site.url(""), "permission": "location", "allow": null });
    browser.send("set-permission", forget);
    ask(&browser, &url, "location", true, false, "at 48");
    answered(&browser, &url, "at 48");

    // A question without an answer is a refusal.
    browser.send(
        "set-permission",
        json!({ "origin": site.url(""), "permission": "location", "allow": null }),
    );
    let page = browser.open(&url);
    page.click("#ask");
    browser.until("S.question");
    let id = browser.get("S.question.id");
    browser.send("dismiss-permission", json!({ "id": id }));
    browser.until("S.page.title === 'error 1' && !S.question");
    browser.close();
}
