//! The address bar names the page on screen, whatever a page does to be taken for another site.

use std::{
    net::TcpListener,
    thread,
    time::{Duration, Instant},
};

use serde_json::json;

use crate::{
    harness::{Browser, profile::Profile},
    proxy::Proxy,
    server::{Answer::*, Site},
};

const FALSE_PAGE: &str = "<title>Bank</title><p>Bank</p>
    <button id=popup onclick=\"
        const popup = window.open('https://bank.test/login');
        popup.document.write('<title>Bank</title><p>Bank</p>');
        popup.location = 'https://bank.test/login';
    \">Sign in</button>";

/// A site that wants to be taken for a bank, whose servers accept connections and never answer.
fn false_bank(options: &[&str], test: impl FnOnce(&Browser)) {
    let site = Site::start(&[("/", Page(FALSE_PAGE)), ("/b", Page("<title>B</title>"))]);
    let bank = TcpListener::bind("127.0.0.1:0").unwrap();
    let bank = (bank.local_addr().unwrap(), bank);
    let proxy = Proxy::start(&[
        ("evil.test", 80, site.address()),
        ("bank.test", 443, bank.0),
        ("slow.test", 443, bank.0),
    ]);
    let mut settings = proxy.settings();
    settings["httpSites"] = json!(["evil.test"]);
    let profile = Profile::new("", settings);
    let browser = profile.start_with(options);
    browser.open("http://evil.test/");
    test(&browser);
    browser.close();
}

/// Checks that something stays true for a while.
#[track_caller]
fn always(browser: &Browser, condition: &str, time: Duration) {
    let end = Instant::now() + time;
    while Instant::now() < end {
        let state = browser.get("JSON.stringify(S.page)");
        assert_eq!(
            browser.get(&format!("Boolean({condition})")),
            true,
            "{state}"
        );
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_page_cannot_show_the_address_of_another_site() {
    false_bank(&[], |browser| {
        let page = browser.page("http://evil.test/");
        for address in ["https://bank.test/login", "http://bank.test/login"] {
            page.eval(&format!(
                "clearInterval(window.timer);
                 window.go = () => {{ location.href = '{address}' }};
                 window.timer = setInterval(go, 200); go()"
            ));
            always(
                browser,
                "S.page.url === 'http://evil.test/' && S.page.connection === 'insecure'
                 && S.tabs.list[0].url === S.page.url",
                Duration::from_millis(1500),
            );
        }

        // The user can go there. There is no padlock before the answer of the site.
        browser.send("navigate", json!({ "input": "https://bank.test/" }));
        browser.until("S.page.url === 'https://bank.test/'");
        always(
            browser,
            "S.page.connection === 'none'",
            Duration::from_millis(300),
        );
        browser.run("stop");
        browser.until("S.page.url === 'http://evil.test/' && S.page.connection === 'insecure'");
    });
}

#[test]
fn a_window_cannot_show_the_address_of_another_site() {
    false_bank(&[], |browser| {
        browser.page("http://evil.test/").click("#popup");
        browser.until("S.tabs.list.length === 2 && S.page.tab !== S.tabs.list[0].id");
        always(
            browser,
            "!(S.page.painted && S.page.url.includes('bank')) && S.page.connection !== 'secure'",
            Duration::from_secs(2),
        );
    });
}

#[test]
fn the_warning_names_the_site_that_was_asked() {
    false_bank(&[], |browser| {
        let page = browser.page("http://evil.test/");
        page.eval("location.href = 'http://bank.test/login'");
        let warning = json!({ "kind": "unencrypted", "address": "http://bank.test/login" });
        assert_eq!(browser.problem(), warning);
        always(
            browser,
            "S.page.url === 'http://bank.test/login' && S.page.site === 'bank.test'",
            Duration::from_millis(500),
        );
        browser.run("back");
        browser.until("S.page.url === 'http://evil.test/' && !S.page.problem");
    });
}

#[test]
fn an_address_replaced_at_once_leaves_no_trace() {
    // Only the page of the interface can tell all that it received.
    false_bank(&["--web"], |browser| {
        let interface = browser.interface();
        interface.eval(
            "Promise.resolve(FILES['bridge.js']).then(({ send }) => {
               window.shown = [];
               window.chrome.webview.addEventListener('message', ({ data }) => {
                 if (data.parts?.page) window.shown.push(data.parts.page.url);
               });
               send('navigate', { input: 'https://slow.test/' });
               send('navigate', { input: 'https://bank.test/' });
             })",
        );
        browser.until("S.page.url === 'https://bank.test/'");
        always(
            browser,
            "S.page.url === 'https://bank.test/'",
            Duration::from_secs(1),
        );
        // The old address must not come back in between.
        let changes = interface.eval("window.shown.filter((url, i, all) => url !== all[i - 1])");
        assert_eq!(
            changes.as_array().unwrap().last().unwrap(),
            "https://bank.test/"
        );
        assert!(!changes.to_string().contains("evil"), "{changes}");
    });
}

#[test]
fn a_late_warning_does_not_replace_the_next_page() {
    false_bank(&[], |browser| {
        browser.send("navigate", json!({ "input": "http://slow.test/" }));
        browser.until("S.page.url === 'https://slow.test/'");
        browser.send("navigate", json!({ "input": "https://bank.test/" }));
        // Longer than the time left to a site to answer over HTTPS.
        always(
            browser,
            "S.page.url === 'https://bank.test/' && !S.page.problem",
            Duration::from_secs(10),
        );
    });
}
