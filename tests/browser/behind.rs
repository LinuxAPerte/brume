//! Tabs opened behind the page on screen. In the economical mode, they ask nothing to any site before the user
//! chooses them.

mod loading;

use std::{thread::sleep, time::Duration};

use serde_json::{Value, json};

use crate::{
    harness::{Browser, profile::Profile},
    server::{Answer::*, Site},
};

const LINKS: &str = "<title>Links</title><link rel=icon href=/icon>
    <p><a id=link href=/target>A <b>good</b>
      page</a>
    <p><a id=bare href=/bare>Bare</a>
    <p><a id=taken href=/target onclick=\"window.open('/window'); return false\">Taken</a>
    <p><a id=kept href=/kept onclick='event.stopPropagation()'>Kept</a>
    <p><button id=script onclick=\"window.open('/window')\">Script</button>
    <form method=post action=/sent><input name=word value=lamp><button id=send>Send</button></form>";

fn site() -> Site {
    Site::start(&[
        ("/links", Page(LINKS)),
        ("/icon", Image),
        ("/target", Page("<title>Target</title>")),
        ("/bare", Page("<p>No title")),
        ("/window", Page("<title>Window</title>")),
        ("/kept", Page("<title>Kept</title>")),
        ("/sent", Page("<title>Sent</title>")),
    ])
}

fn last(browser: &Browser, field: &str) -> Value {
    browser.get(&format!("S.tabs.list.at(-1).{field}"))
}

/// What the drawn bars say of the tabs.
fn names(browser: &Browser) -> Vec<String> {
    browser.names_of("Tab(")
}

fn choose_last(browser: &Browser) {
    let id = last(browser, "id");
    browser.send("select-tab", json!({ "id": id }));
}

/// Opens a link of the page with the menu.
fn open_behind(browser: &Browser, site: &Site, link: &str, tabs: usize) {
    browser.page(&site.url("/links")).right_click(link);
    browser.until("S.menu");
    let command = json!({ "image": false, "background": true });
    browser.send("open-from-menu", command);
    browser.until(&format!("S.tabs.list.length === {tabs}"));
}

#[test]
fn a_tab_opened_behind_only_loads_once_it_is_chosen() {
    let site = site();
    let profile = Profile::new("", json!({ "memorySaver": "economical" }));
    let mut browser = profile.start();
    browser.open(&site.url("/links"));
    browser.until("S.tabs.list[0].icon");
    let requests = site.requests();

    open_behind(&browser, &site, "#link", 2);
    assert_eq!(last(&browser, "waiting"), true);
    assert_eq!(last(&browser, "title"), "A good page");
    assert_eq!(last(&browser, "url"), site.url("/target"));
    assert_ne!(last(&browser, "icon"), Value::Null);
    if browser.is_native() {
        assert_eq!(names(&browser), ["Links", "A good page, Not loaded yet"]);
    } else {
        let label = "document.querySelector('.tab-waiting')?.ariaLabel";
        assert_ne!(browser.interface().eval(label), Value::Null);
    }
    // Time for a request to leave.
    sleep(Duration::from_secs(1));
    assert_eq!(site.requests(), requests);

    // The engine starts again, and only the page on screen comes back.
    browser.post("set", json!({ "change": { "language": "french" } }));
    browser.wait_for_new_engine();
    browser.loaded(&site.url("/links"));
    sleep(Duration::from_secs(1));
    assert_eq!(last(&browser, "waiting"), true);
    assert_eq!(last(&browser, "title"), "A good page");
    assert_eq!(site.count("/target"), 0);

    choose_last(&browser);
    browser.loaded(&site.url("/target"));
    browser.until("S.page.title === 'Target'");
    assert_eq!(last(&browser, "waiting"), false);
    assert_eq!(site.count("/target"), 1);
    browser.close();
}

#[test]
fn what_was_guessed_leaves_with_the_wait() {
    let site = site();
    let profile = Profile::new("", json!({ "memorySaver": "economical" }));
    let browser = profile.start();
    browser.open(&site.url("/links"));
    browser.until("S.tabs.list[0].icon");
    open_behind(&browser, &site, "#bare", 2);
    choose_last(&browser);
    browser.loaded(&site.url("/bare"));
    browser.until("S.page.title !== 'Bare'");
    assert_eq!(last(&browser, "icon"), Value::Null);

    // An address without any text is shown whole.
    let command = json!({ "input": site.url("/target?utm_source=x&id=1"), "newTab": true, "background": true });
    browser.send("navigate", command);
    browser.until("S.tabs.list.length === 3");
    assert_eq!(last(&browser, "title"), "");
    assert_eq!(last(&browser, "url"), site.url("/target?id=1"));
    if browser.is_native() {
        let shown = names(&browser).pop().unwrap();
        assert!(shown.ends_with("/target?id=1, Not loaded yet"), "{shown}");
    } else {
        let shown = "[...document.querySelectorAll('.tab-title')].at(-1).textContent";
        let shown = browser.interface().eval(shown);
        assert!(shown.as_str().unwrap().ends_with("/target?id=1"), "{shown}");
    }
    assert_eq!(site.count("/target?id=1"), 0);
    browser.close();
}

#[test]
fn a_link_pressed_with_ctrl_or_the_middle_button_waits() {
    let site = site();
    let profile = Profile::new("", json!({ "memorySaver": "economical" }));
    let browser = profile.start();
    let page = browser.open(&site.url("/links"));
    browser.until("S.tabs.list[0].icon");
    let requests = site.requests();
    page.ctrl_click("#link");
    browser.until("S.tabs.list.length === 2");
    page.middle_click("#bare");
    browser.until("S.tabs.list.length === 3");
    let titles = "S.tabs.list.map((tab) => [tab.title, tab.waiting])";
    let expected = json!([["Links", false], ["A good page", true], ["Bare", true]]);
    assert_eq!(browser.get(titles), expected);
    assert_eq!(browser.get("S.page.title"), "Links");
    sleep(Duration::from_secs(1));
    assert_eq!(site.requests(), requests);

    browser.run("next-tab");
    let page = browser.loaded(&site.url("/target"));
    assert_eq!(page.eval("opener"), Value::Null);
    assert_eq!(site.count("/bare"), 0);
    browser.close();
}

/// Presses something with Ctrl, and waits for the title of the page that opens at once.
fn press_and_wait(browser: &Browser, site: &Site, selector: &str, title: &str) {
    browser.page(&site.url("/links")).ctrl_click(selector);
    browser.until(&format!(
        "S.tabs.list.some((tab) => tab.title === '{title}')"
    ));
    assert_eq!(browser.get("S.tabs.list.some((tab) => tab.waiting)"), false);
}

#[test]
fn a_form_sent_with_ctrl_keeps_what_it_holds() {
    let site = site();
    let profile = Profile::new("", json!({ "memorySaver": "economical" }));
    let browser = profile.start();
    browser.open(&site.url("/links"));
    press_and_wait(&browser, &site, "#send", "Sent");
    let requests = site.requests();
    let sent = requests.iter().find(|request| request.path == "/sent");
    assert_eq!(sent.unwrap().body, b"word=lamp");
    browser.close();
}

#[test]
fn a_press_that_the_page_takes_opens_what_it_wants_at_once() {
    let site = site();
    let profile = Profile::new("", json!({ "memorySaver": "economical" }));
    let browser = profile.start();
    browser.open(&site.url("/links"));
    let links = browser.get("S.tabs.active");
    for selector in ["#script", "#taken"] {
        press_and_wait(&browser, &site, selector, "Window");
        let window = browser.page(&site.url("/window"));
        assert_eq!(window.eval("opener !== null"), true, "{selector}");
        window.eval("setTimeout(close) && 0");
        browser.until("S.tabs.list.length === 1");
        browser.send("select-tab", json!({ "id": links }));
    }
    press_and_wait(&browser, &site, "#kept", "Kept");
    assert_eq!(site.count("/target"), 0);
    browser.close();
}

#[test]
fn a_site_only_gets_its_strict_cookies_from_its_own_links() {
    for mode in ["economical", "balanced"] {
        check_strict_cookies(mode);
    }
}

fn check_strict_cookies(mode: &str) {
    let own = "<title>Own</title><a id=own href=/visit?own>x</a>
        <script>
          document.cookie = 'lax=1; SameSite=Lax';
          document.cookie = 'strict=1; SameSite=Strict';
        </script>";
    let site = Site::start(&[
        ("/own", Page(own)),
        ("/visit", Page("<title>Visit</title>")),
    ]);
    let other = format!(
        "<title>Other</title><a id=other href='{}'>x</a>",
        site.url_of("localhost", "/visit?other")
    );
    let other = Site::start(&[("/", Page(other.leak()))]);
    let profile = Profile::new("", json!({ "memorySaver": mode }));
    let browser = profile.start();
    let mut tabs = 1;
    for (page, link, cookies) in [
        (site.url_of("localhost", "/own"), "own", "lax=1; strict=1"),
        (other.url("/"), "other", "lax=1"),
    ] {
        let view = browser.open(&page);
        for way in ["key", "menu"] {
            tabs += 1;
            let links = browser.get("S.tabs.active");
            if way == "key" {
                view.ctrl_click(&format!("#{link}"));
            } else {
                view.right_click(&format!("#{link}"));
                browser.until("S.menu");
                let command = json!({ "image": false, "background": true });
                browser.send("open-from-menu", command);
            }
            browser.until(&format!("S.tabs.list.length === {tabs}"));
            let id = browser.get("Math.max(...S.tabs.list.map((tab) => tab.id))");
            let waits = format!("S.tabs.list.find((tab) => tab.id === {id}).waiting");
            assert_eq!(browser.get(&waits), mode == "economical");
            browser.send("select-tab", json!({ "id": id }));
            browser.until("S.page.title === 'Visit' && !S.page.loading && !S.page.canGoBack");
            let requests = site.requests();
            let visit = requests
                .iter()
                .rfind(|one| one.path.ends_with(link))
                .unwrap();
            assert_eq!(
                visit.cookies.as_deref(),
                Some(cookies),
                "{mode}, {link}, {way}"
            );
            browser.send("select-tab", json!({ "id": links }));
        }
        assert_eq!(site.count(&format!("/visit?{link}")), 2);
    }
    browser.close();
}
