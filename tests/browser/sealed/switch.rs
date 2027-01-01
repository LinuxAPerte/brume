//! The switch of what holds back a typed text, which is not the one of the blocker.

use serde_json::json;

use super::visitor::{EMAIL, page, received, stopped, type_in};
use crate::{
    harness::{profile::Profile, wait_until},
    server::{Answer::*, Site},
};

const FORM: &str = "<input id=field type=email><script>
    field.oninput = () => field.value.length > 14 && post('/raw', field.value);</script>";

#[test]
fn a_text_stays_without_the_blocker() {
    let other = Site::start(&[]);
    let site = Site::start(&[("/", Page(page(&other, FORM)))]);
    let profile = Profile::new("", json!({ "blocker": false }));
    let browser = profile.start();
    type_in(&browser.open(&site.url("/")), "#field", EMAIL);
    stopped(&browser);
    assert_eq!(received(&other), [""; 0]);

    // The other way round too: this switch leaves the blocker as it is.
    browser.set("blocker", json!(true));
    browser.set("holdTyped", json!(false));
    assert_eq!(browser.get("S.settings.blocker"), json!(true));
    browser.close_with_a_text();
}

#[test]
fn the_switch_counts_at_once_and_stays() {
    let other = Site::start(&[]);
    let site = Site::start(&[("/", Page(page(&other, FORM)))]);
    let address = site.url("/");
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let view = browser.open(&address);
    type_in(&view, "#field", EMAIL);
    stopped(&browser);
    browser.set("holdTyped", json!(false));
    view.call("Input.insertText", json!({ "text": "x" }));
    wait_until("the text leaves", || other.count("/raw") > 0);
    browser.close_with_a_text();

    let browser = profile.start();
    assert_eq!(browser.get("S.settings.holdTyped"), json!(false));
    other.forget();
    let view = browser.open(&address);
    type_in(&view, "#field", EMAIL);
    wait_until("the text leaves again", || other.count("/raw") > 0);
    assert_eq!(browser.get("S.page.sealed"), json!([]));

    browser.set("holdTyped", json!(true));
    other.forget();
    type_in(&browser.open(&address), "#field", EMAIL);
    stopped(&browser);
    assert_eq!(received(&other), [""; 0]);
    browser.close_with_a_text();
}
