//! Pages that nothing would give again: what follows a password or a form, and the results of a link that
//! works once.

use serde_json::json;

use super::{DELAYS, hide_until_others_close, select, site, step, wait_for_step};
use crate::{
    harness::profile::Profile,
    server::{Answer::*, Site},
};

const LOGIN: &str = "<title>Login</title><input id=name><button id=press onclick=\"location = '/phone'\">x</button>";
const CARD: &str = "<title>Card</title><input id=name>
    <button id=press onclick=\"location = `http://localhost:${location.port}/bank`\">x</button>";
/// The browser filled it: nothing was typed.
const FILLED: &str =
    "<title>Filled</title><form action=/approve><input type=password value=x id=name></form>";
const PASSWORD: &str = "<title>Password</title><input type=password>";
const CODE: &str = "<title>Code</title><input autocomplete=one-time-code>";
const DIGITS: &str = "<title>Digits</title><input inputmode=numeric maxlength=6>";
const PAY: &str =
    "<title>Pay</title><form method=post action=/paid><button id=press>x</button></form>";

#[test]
fn a_page_that_nothing_would_give_again_is_never_closed() {
    let pages = Site::start(&[
        ("/login", Page(LOGIN)),
        ("/phone", Page("<title>Phone</title>")),
        ("/card", Page(CARD)),
        ("/bank", Page("<title>Bank</title>")),
        ("/filled", Page(FILLED)),
        ("/approve", Page("<title>Approve</title>")),
        ("/password", Page(PASSWORD)),
        ("/code", Page(CODE)),
        ("/digits", Page(DIGITS)),
        ("/pay", Page(PAY)),
        ("/paid", Redirect("/result")),
        ("/result", Page("<title>Result</title>")),
        ("/back", Redirect("/thanks")),
        ("/thanks", Page("<title>Thanks</title>")),
        ("/short", Redirect("/short/complete")),
        ("/short/complete", Page("<title>Complete</title>")),
    ]);
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&DELAYS);
    let page = browser.open(&pages.url("/login"));
    page.eval("document.querySelector('#name').focus()");
    page.type_text("ada");
    page.click("#press");
    browser.loaded(&pages.url("/phone"));
    browser.open_tab(&pages.url("/pay")).click("#press");
    browser.loaded(&pages.url("/result"));
    let page = browser.open_tab(&pages.url("/card"));
    page.eval("document.querySelector('#name').focus()");
    page.type_text("4970");
    page.click("#press");
    browser.loaded(&pages.url_of("localhost", "/bank"));
    let page = browser.open_tab(&pages.url("/filled"));
    page.click("#name");
    let enter = json!({ "type": "keyDown", "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13, "text": "\r" });
    page.call("Input.dispatchKeyEvent", enter);
    browser.loaded(&pages.url("/approve?"));
    for path in ["/password", "/code", "/digits"] {
        browser.open_tab(&pages.url(path));
    }
    for (path, end) in [("/back?id=7", "/thanks"), ("/short", "/short/complete")] {
        browser.send(
            "navigate",
            json!({ "input": pages.url(path), "newTab": true }),
        );
        browser.loaded(&pages.url(end));
    }
    hide_until_others_close(&browser, &site);
    wait_for_step(&browser, "Complete", "closed");
    let titles = [
        "Phone", "Result", "Bank", "Approve", "Password", "Code", "Digits", "Thanks",
    ];
    let is_closed = |title: &&str| browser.get(&step(title)) == "closed";
    let lost: Vec<_> = titles.into_iter().filter(is_closed).collect();
    assert_eq!(lost, [""; 0]);

    // Once the tab has left the site, its page is like any other.
    select(&browser, "Phone");
    browser.open(&pages.url_of("localhost", "/thanks"));
    browser.open_tab(&site.url("/front"));
    browser.until("S.tabs.list[0].sleep === 'closed'");
    browser.close();
}
