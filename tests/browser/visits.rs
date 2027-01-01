//! The pages behind the buttons that go back and forward, with a right click.

use serde_json::{Value, json};

use crate::{
    harness::{Browser, profile::Profile},
    server::{Answer::Page, Site},
    settings_pages::in_each_style,
};

/// Pages are closed soon after they are hidden.
const DELAYS: [&str; 2] = ["--sleep-after", "1,3"];

fn site() -> Site {
    Site::start(&[
        (
            "/a",
            Page("<title>First</title><a id=next href=/b>next</a>"),
        ),
        (
            "/b",
            Page("<title>Second</title><a id=next href=/c>next</a>"),
        ),
        (
            "/c",
            Page("<title>Third</title><a id=next href=/d>next</a>"),
        ),
        ("/d", Page("<title></title>last")),
        ("/front", Page("<title>Front</title>front")),
    ])
}

fn walk(browser: &Browser, site: &Site) {
    browser.open(&site.url("/a")).click("#next");
    browser.loaded(&site.url("/b")).click("#next");
    browser.loaded(&site.url("/c")).click("#next");
    browser.loaded(&site.url("/d"));
    browser.until("S.page.canGoBack");
}

/// It is still drawn while it leaves.
fn gone(browser: &Browser) {
    browser.until("!V.panel");
    browser
        .interface()
        .until("!document.querySelector('.menu')");
}

/// The menu goes away without a choice.
fn leave(browser: &Browser) {
    browser.interface().eval(
        "document.querySelector('.menu').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))",
    );
    gone(browser);
}

/// Opens the menu of a button like the user, and returns its lines.
fn menu(browser: &Browser, button: &str) -> Value {
    let interface = browser.interface();
    interface.right_click(button);
    interface.until("document.querySelector('.menu')");
    interface
        .eval("[...document.querySelectorAll('.menu .menu-item')].map((item) => item.textContent)")
}

fn choose(browser: &Browser, line: usize) {
    browser
        .interface()
        .click(&format!(".menu .menu-item:nth-child({line})"));
    gone(browser);
}

#[test]
fn a_right_click_shows_the_pages_to_go_back_to() {
    for settings in in_each_style(json!({})) {
        for layout in ["vertical", "horizontal"] {
            let mut settings = settings.clone();
            settings["tabLayout"] = json!(layout);
            let site = site();
            let profile = Profile::new("", settings);
            let browser = profile.start_with(&["--web"]);
            walk(&browser, &site);
            assert_eq!(
                menu(&browser, "#back-button"),
                json!(["Third", "Second", "First"])
            );
            choose(&browser, 3);
            browser.loaded(&site.url("/a"));
            browser.until("!S.page.canGoBack && S.page.canGoForward");
            // A page without a title is known by its address.
            assert_eq!(
                menu(&browser, "#forward-button"),
                json!(["Second", "Third", site.url("/d")])
            );
            choose(&browser, 2);
            browser.loaded(&site.url("/c"));
            // Nothing was lost on the way.
            assert_eq!(menu(&browser, "#back-button"), json!(["Second", "First"]));
            leave(&browser);
            browser.close();
        }
    }
}

#[test]
fn the_pages_of_a_tab_that_was_closed_to_save_memory_are_still_there() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--web", DELAYS[0], DELAYS[1]]);
    walk(&browser, &site);
    browser.open_tab(&site.url("/front"));
    browser.until("S.tabs.list[0].sleep === 'closed'");
    let id = browser.get("S.tabs.list[0].id");
    browser.send("select-tab", json!({ "id": id }));
    browser.loaded(&site.url("/d"));
    assert_eq!(
        menu(&browser, "#back-button"),
        json!(["Third", "Second", "First"])
    );
    choose(&browser, 2);
    browser.loaded(&site.url("/b"));
    assert_eq!(menu(&browser, "#back-button"), json!(["First"]));
    leave(&browser);
    browser.close();
}

#[test]
fn the_side_of_the_mouse_goes_back_even_after_a_sleep() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--web", DELAYS[0], DELAYS[1]]);
    walk(&browser, &site);
    let go = |from: &str, is_back, to: &str| {
        browser
            .page(&site.url(from))
            .go_with_the_mouse("body", is_back);
        browser.loaded(&site.url(to));
        // One press is one page.
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert_eq!(browser.get("S.page.url"), json!(site.url(to)));
    };
    go("/d", true, "/c");
    go("/c", true, "/b");
    go("/b", false, "/c");
    browser.open_tab(&site.url("/front"));
    browser.until("S.tabs.list[0].sleep === 'closed'");
    let id = browser.get("S.tabs.list[0].id");
    browser.send("select-tab", json!({ "id": id }));
    browser.loaded(&site.url("/c"));
    go("/c", true, "/b");
    go("/b", true, "/a");
    go("/a", false, "/b");
    browser.close();
}

/// Drops what a page gives on the tabs, like the mouse.
fn drop_on(browser: &Browser, selector: &str, kind: &str, value: &str) {
    let interface = browser.interface();
    let place = interface.eval(&format!(
        "(() => {{ const {{ x, y, width, height }} = document.querySelector('{selector}').getBoundingClientRect();
        return [x + width / 2, y + height / 2] }})()"
    ));
    for step in ["dragEnter", "dragOver", "drop"] {
        interface.call(
            "Input.dispatchDragEvent",
            json!({
                "type": step, "x": place[0], "y": place[1],
                "data": { "items": [{ "mimeType": kind, "data": value }], "dragOperationsMask": 19 },
            }),
        );
    }
}

#[test]
fn a_link_dropped_on_the_tabs_opens_and_nothing_else_does() {
    for settings in in_each_style(json!({})) {
        for layout in ["vertical", "horizontal"] {
            let mut settings = settings.clone();
            settings["tabLayout"] = json!(layout);
            let site = site();
            let profile = Profile::new("", settings);
            let browser = profile.start_with(&["--web"]);
            browser.open(&site.url("/a"));
            for (kind, value) in [
                ("text/uri-list", "file:///C:/Windows/win.ini"),
                ("text/uri-list", "javascript:alert(1)"),
                ("text/plain", "https://words.test/"),
            ] {
                drop_on(&browser, ".new-tab", kind, value);
            }
            // The page beside them is not a place for it.
            browser.run("new-tab");
            browser.until("S.page.kind === 'new-tab'");
            browser
                .interface()
                .until("document.querySelector('.new-tab-content')");
            drop_on(
                &browser,
                ".new-tab-content",
                "text/uri-list",
                &site.url("/b"),
            );
            browser.run("close-tab");
            browser.until("S.page.kind === 'page'");
            std::thread::sleep(std::time::Duration::from_millis(500));
            assert_eq!(browser.get("S.tabs.list.length"), json!(1));
            assert_eq!(browser.get("S.page.url"), json!(site.url("/a")));
            drop_on(&browser, ".new-tab", "text/uri-list", &site.url("/b"));
            browser.loaded(&site.url("/b"));
            assert_eq!(browser.get("S.tabs.list.length"), json!(2));
            assert_eq!(
                browser
                    .interface()
                    .eval("document.querySelector('.takes-link')"),
                json!(null)
            );
            browser.close();
        }
    }
}

/// The menu can be on a shared screen, long after the page that is hidden from it.
#[test]
fn the_name_of_a_hidden_site_is_not_in_the_list() {
    let site = site();
    let profile = Profile::new("", json!({ "veiledSites": ["localhost"] }));
    let browser = profile.start_with(&["--web"]);
    browser.open(&site.url("/a"));
    browser.open(&site.url_of("localhost", "/b"));
    browser.open(&site.url("/c"));
    browser.until("S.page.canGoBack && !S.window.veil");
    assert_eq!(menu(&browser, "#back-button"), json!(["First"]));
    choose(&browser, 1);
    browser.loaded(&site.url("/a"));
    browser.close();
}
