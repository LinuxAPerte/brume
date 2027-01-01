//! What the tests of `sealed` share: the page of the visitor, and what the user does there.

use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    harness::{Browser, devtools::Page as View, wait_until},
    server::Site,
};

pub const EMAIL: &str = "zoe.martin@example.org";

/// Everything the page of the visitor needs to speak to OTHER, in every way that the engine has.
const TOOLS: &str = "<script>
    const post = (path, body, more) =>
      fetch('OTHER' + path, { method: 'POST', mode: 'no-cors', body, ...more }).catch(() => {});
    const hash = async (text) => [...new Uint8Array(await crypto.subtle.digest('SHA-256',
      new TextEncoder().encode(text)))].map((byte) => byte.toString(16).padStart(2, '0')).join('');
    const zip = (text) => new Response(new Blob([text]).stream()
      .pipeThrough(new CompressionStream('gzip'))).blob();
</script>";

pub fn page(other: &Site, html: &str) -> &'static str {
    let html = format!("<title>P</title>{TOOLS}{html}");
    html.replace("OTHER", &other.url_of("localhost", "")).leak()
}

pub fn type_in(view: &View, field: &str, text: &str) {
    view.click(field);
    // The time that a hand needs to go from the mouse to the keyboard.
    thread::sleep(Duration::from_millis(200));
    for piece in text.chars().collect::<Vec<_>>().chunks(7) {
        let piece: String = piece.iter().collect();
        view.call("Input.insertText", json!({ "text": piece }));
    }
}

/// Paths that the other site received, without those that only prove that it can be reached.
pub fn received(other: &Site) -> Vec<String> {
    let requests = other.requests().into_iter();
    requests
        .map(|request| request.path)
        .filter(|path| !path.starts_with("/ping") && !path.starts_with("/favicon"))
        .collect()
}

pub const ALLOW: &str = ".docked-notice .button.is-small";

/// The user lets the site have what was typed.
pub fn allow(browser: &Browser) {
    if browser.is_native() {
        browser.allow_part("AllowSealed");
    } else {
        browser.interface().allow(ALLOW);
    }
}

pub fn stopped(browser: &Browser) -> serde_json::Value {
    if browser.is_native() {
        browser.until("S.page.sealed.length");
        wait_until("the notice", || browser.has_part("AllowSealed"));
    } else {
        browser.until("S.page.sealed.length && document.querySelector('.docked-notice')");
    }
    browser.get("[S.page.sealed[0].host, S.page.sealed[0].kind]")
}
