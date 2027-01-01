use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{Answer::*, Site},
};

/// Loads the same things from two hosts.
const PAGE: &str = "<title>P</title><body><script>
    for (const host of ['ads', 'content']) {
      const from = `//${host}.localhost:${location.port}`;
      new Image().src = `${from}/image`;
      fetch(`${from}/fetch`).catch(() => {});
      new WebSocket(`ws:${from}/socket`);
      const frame = document.createElement('iframe');
      frame.src = `${from}/frame`;
      document.body.append(frame);
    }
    </script>";

const PARTS: &[&str] = &["/fetch", "/frame", "/image", "/socket"];

fn site() -> Site {
    Site::start(&[
        ("/p", Page(PAGE)),
        ("/image", Image),
        ("/fetch", Page("")),
        ("/frame", Page("")),
    ])
}

/// Opens the page and waits until everything that is not blocked was asked.
fn open(browser: &Browser, site: &Site) {
    site.forget();
    browser.open(&site.url("/p"));
    wait_until("the content is asked", || {
        site.asked("content", PARTS) == PARTS
    });
}

#[test]
fn a_filter_stops_every_kind_of_request() {
    let site = site();
    let profile = Profile::new("||ads.localhost^", json!({}));
    let browser = profile.start();
    open(&browser, &site);
    browser.until("S.page.blocked === 4");
    assert_eq!(
        browser.get("S.page.blockedHosts"),
        json!([["ads.localhost", 4]])
    );
    assert_eq!(site.asked("ads", PARTS), [""; 0]);

    // The switch of the site panel sends these two commands at once.
    let exception = |included: bool| {
        site.forget();
        browser.post(
            "set-site",
            json!({ "site": "127.0.0.1", "list": "unblocked", "included": included }),
        );
        browser.run("reload");
        wait_until("the content is asked", || {
            site.asked("content", PARTS) == PARTS
        });
        browser.loaded(&site.url("/p"));
    };
    exception(true);
    wait_until("nothing is blocked any more", || {
        site.asked("ads", PARTS) == PARTS
    });
    assert_eq!(
        browser.get("[S.page.blocked, S.page.blockerOff]"),
        json!([0, true])
    );

    exception(false);
    browser.until("S.page.blocked === 4");
    assert_eq!(site.asked("ads", PARTS), [""; 0]);

    site.forget();
    browser.set("blocker", json!(false));
    browser.run("reload");
    wait_until("the blocker is off", || site.asked("ads", PARTS) == PARTS);
    browser.close();
}

#[test]
fn the_rules_can_change_after_a_crash_of_the_extension() {
    let site = site();
    let profile = Profile::new("||ads.localhost^", json!({}));
    let browser = profile.start();
    open(&browser, &site);
    browser.until("S.page.blocked === 4");

    browser.blocker().crash();
    browser.post(
        "set-site",
        json!({ "site": "127.0.0.1", "list": "unblocked", "included": true }),
    );
    browser.run("reload");
    wait_until("nothing is blocked any more", || {
        site.asked("ads", PARTS) == PARTS
    });
    browser.close();
}

#[test]
fn a_blocked_page_can_be_opened_anyway() {
    let site = site();
    let blocked = site.url_of("ads.localhost", "/frame");
    let profile = Profile::new("||ads.localhost^$document", json!({}));
    // Only this interface can be heard all the time.
    let browser = profile.start_with(&["--web"]);
    browser.interface().eval(
        "window.explanations = [];
         window.chrome.webview.addEventListener('message', ({ data }) => {
           const problem = data.parts?.page?.problem;
           if (problem) explanations.push(problem.kind);
         })",
    );
    browser.send("navigate", json!({ "input": blocked }));
    let problem = json!({ "kind": "blocked", "address": blocked });
    assert_eq!(browser.problem(), problem);
    // No other explanation, not even for a moment.
    let explanations = browser.get("[...new Set(explanations)]");
    assert_eq!(explanations, json!(["blocked"]));
    assert_eq!(site.asked("ads", PARTS), [""; 0]);

    browser.send("open-blocked-page", json!({}));
    browser.loaded(&blocked);
    assert_eq!(site.asked("ads", PARTS), ["/frame"]);
    browser.close();

    // This choice ends with the session.
    let browser = profile.start_at(&blocked);
    assert_eq!(browser.problem(), problem);
    browser.close();
}

#[test]
fn each_tab_has_its_own_count() {
    const ONE: &str = "<title>One</title><img src='//ads.localhost/1'>";
    const TWO: &str =
        "<title>Two</title><img src='//ads.localhost/1'><img src='//ads.localhost/2'>";
    let site = Site::start(&[
        ("/first", Page("<title>First</title>")),
        ("/last", Page("<title>Last</title>")),
        ("/one", Page(ONE)),
        ("/two", Page(TWO)),
    ]);
    let profile = Profile::new("||ads.localhost^", json!({}));
    let browser = profile.start();
    let behind = |path: &str| {
        let command = json!({ "input": site.url(path), "newTab": true });
        browser.post("navigate", command);
    };
    browser.open(&site.url("/first"));
    let first = browser.get("S.tabs.active");
    let command = json!({ "input": site.url("/last"), "newTab": true });
    browser.send("navigate", command);
    browser.until("S.page.title === 'Last' && !S.page.loading");

    // Each one goes near the tab it comes from: the second one created is first in the list.
    behind("/one");
    browser.post("select-tab", json!({ "id": first }));
    behind("/two");
    browser.until("S.tabs.list.map((tab) => tab.title).join() === 'First,Last,Two,One'");
    for (title, count) in [("Two", 2), ("One", 1)] {
        let id = browser.get(&format!(
            "S.tabs.list.find((tab) => tab.title === '{title}').id"
        ));
        browser.send("select-tab", json!({ "id": id }));
        browser.until(&format!(
            "S.page.title === '{title}' && S.page.blocked === {count}"
        ));
    }
    browser.close();
}

#[test]
fn what_a_page_asked_for_does_not_count_for_the_next_one() {
    let site = Site::start(&[
        ("/ad", Page("<title>A</title><img src=/blocked.png>")),
        ("/calm", Page("<title>C</title>")),
        ("/file.txt", File),
    ]);
    let profile = Profile::new("/blocked.png", json!({}));
    let browser = profile.start();
    for wait in [0, 30, 60, 90, 120, 200] {
        browser.open(&site.url("/ad"));
        thread::sleep(Duration::from_millis(wait));
        browser.open(&site.url("/calm"));
        thread::sleep(Duration::from_millis(600));
        assert_eq!(browser.get("S.page.blocked"), 0, "after {wait} ms");
    }
    // A file does not take the place of the page.
    browser.open(&site.url("/ad"));
    browser.until("S.page.blocked === 1");
    browser.send("navigate", json!({ "input": site.url("/file.txt") }));
    browser.until("S.downloads[0]?.state === 'done' && !S.page.loading");
    assert_eq!(browser.get("S.page.blocked"), 1);
    browser.close();
}

#[test]
fn elements_are_hidden_when_they_come_and_after_each_change_of_address() {
    const GROWING: &str = "<title>G</title><body><p data-ad>Ad</p><p>Text</p>
        <iframe src='/frame'></iframe><script>
        const add = (name) => document.body.append(Object.assign(document.createElement('p'), { className: name }));
        const isHidden = (name, page = document) => getComputedStyle(page.querySelector(name)).display === 'none';
        </script>";
    let site = Site::start(&[
        ("/p", Page(GROWING)),
        ("/frame", Page("<title>F</title><p data-ad>Ad</p>")),
    ]);
    let list = "##[data-ad]\n##.one\n##.two\n##.three\n##.four\n@@/quiet^$elemhide";
    let profile = Profile::new(list, json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/p"));
    let in_frame = "isHidden('[data-ad]', document.querySelector('iframe').contentDocument)";
    for _ in 0..2 {
        page.until("isHidden('[data-ad]')");
        page.until(in_frame);
        for name in ["one", "two"] {
            page.eval(&format!("add('{name}')"));
            page.until(&format!("isHidden('.{name}')"));
        }
        // The list leaves this address alone, and the page goes there without loading anything.
        page.eval("history.pushState(null, '', '/quiet'); add('three')");
        thread::sleep(Duration::from_secs(1));
        assert_eq!(page.eval("isHidden('.three')"), false);
        page.eval("history.pushState(null, '', '/p'); add('four')");
        page.until("isHidden('.four')");
        assert_eq!(page.eval("isHidden('[data-ad]')"), true);
        // The same address again is another document, which has received nothing.
        page.eval("location.reload()");
        page.until("document.readyState === 'complete' && !document.querySelector('.four')");
    }
}

#[test]
fn a_page_that_comes_back_still_hides_what_the_next_page_had() {
    const PAGE: &str = "<title>P</title><body><p class='one'>Ad</p><p>Text</p><script>
        const add = (name) => document.body.append(Object.assign(document.createElement('p'), { className: name }));
        const isHidden = (name) => getComputedStyle(document.querySelector(name)).display === 'none';
        </script>";
    let site = Site::start(&[("/first", Page(PAGE)), ("/next", Page(PAGE))]);
    let profile = Profile::new("##.one\n##.two", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/first"));
    page.until("isHidden('.one')");
    page.eval("location.href = '/next'");
    page.until("location.pathname === '/next' && isHidden('.one')");
    page.eval("add('two')");
    page.until("isHidden('.two')");
    page.eval("history.back()");
    // It starts again, or comes back as it was: the engine decides.
    page.until("location.pathname === '/first' && isHidden('.one')");
    page.eval("add('two')");
    page.until("isHidden('.two')");
}
