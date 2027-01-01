//! What a shared screen shows of the browser.

use std::{thread, time::Duration};

use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;

use crate::{
    harness::{Browser, devtools::Page as View, profile::Profile, wait_until},
    server::{Answer::*, Site},
};

const LISTS: &str = "<title>Lists</title><select id=list><option>One<option>Two</select>
    <select id=long size=3><option>One<option>Two</select>";
const ACCOUNT: &str = "<title>My account</title><body style='background: rgb(0, 200, 0)'>";

fn site() -> Site {
    Site::start(&[
        ("/account", Page(ACCOUNT)),
        ("/news", Page("<title>News</title>")),
    ])
}

fn wait_for_capture(browser: &Browser, expected: bool) {
    wait_until("the veil follows the page", || {
        browser.is_captured() == expected
    });
}

/// Opens the list of a page, chooses its second line, and counts the windows seen meanwhile.
fn windows_of_the_list(browser: &Browser, page: &View) -> usize {
    page.eval("list.value = 'One'");
    page.click("#list");
    page.until("list.matches(':open')");
    // The time that a window needs to appear.
    thread::sleep(Duration::from_millis(500));
    let count = browser.windows_of_the_engine();
    for (key, code) in [("ArrowDown", 40), ("Enter", 13)] {
        for kind in ["rawKeyDown", "keyUp"] {
            let key = json!({ "type": kind, "key": key, "windowsVirtualKeyCode": code });
            page.call("Input.dispatchKeyEvent", key);
        }
    }
    page.until("!list.matches(':open') && list.value === 'Two'");
    count
}

#[test]
fn the_veil_also_hides_the_lists_of_the_pages() {
    let other = Site::start(&[("/frame", Page(LISTS))]);
    let frame = other.url_of("localhost", "/frame");
    let html = format!("{LISTS}<iframe src='{frame}' style='height: 200px'></iframe>");
    let site = Site::start(&[("/", Page(html.leak()))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/"));
    let frame = browser.page(&frame);
    let views = [&page, &frame];
    let look = "getComputedStyle(list).appearance";
    assert_eq!(
        views.map(|view| windows_of_the_list(&browser, view)),
        [1, 1]
    );

    browser.run("veil");
    for view in views {
        view.until(&format!("{look} === 'base-select'"));
    }
    assert_eq!(
        views.map(|view| windows_of_the_list(&browser, view)),
        [0, 0]
    );
    assert_ne!(
        page.eval("getComputedStyle(long).appearance"),
        "base-select"
    );
    // The next page of the tab is under the veil too.
    page.eval("setTimeout(() => location.reload()); window.isOld = true");
    page.until("!window.isOld && document.readyState === 'complete'");
    page.until(&format!("{look} === 'base-select'"));
    assert_eq!(windows_of_the_list(&browser, &page), 0);

    browser.run("veil");
    wait_for_capture(&browser, true);
    page.until(&format!("{look} !== 'base-select'"));
    assert_eq!(windows_of_the_list(&browser, &page), 1);
    // A line was chosen in a form.
    browser.close_with_a_text();
}

#[test]
fn a_key_takes_the_window_out_of_the_shared_screens() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/account"));
    wait_until("the page is drawn", || {
        browser.color(0.6, 0.6) == [0, 200, 0]
    });
    assert!(browser.is_captured());
    assert_eq!(browser.window().title(), "My account — Brume");

    browser.run("veil");
    assert!(!browser.is_captured());
    browser.until("S.window.veil === 'window'");
    // The pixels that Windows gives to another program are empty.
    assert_eq!(browser.color(0.6, 0.6), [0, 0, 0]);
    assert_eq!(browser.window().title(), "Brume");

    browser.run("veil");
    wait_for_capture(&browser, true);
    wait_until("the page is seen again", || {
        browser.color(0.6, 0.6) == [0, 200, 0]
    });
    browser.close();
}

#[test]
fn a_chosen_site_is_never_seen() {
    let site = site();
    // The same server under two names.
    let account = site.url("/account");
    let news = site.url("/news").replace("127.0.0.1", "localhost");
    let profile = Profile::new("", json!({ "veiledSites": ["127.0.0.1"] }));
    let browser = profile.start();
    browser.open(&news);
    assert!(browser.is_captured());
    browser.open(&account);
    assert!(!browser.is_captured());
    browser.until("S.window.veil === 'site' && S.page.veiled");
    // The user takes their own veil off: the one of the site is still there.
    browser.run("veil");
    browser.wait_for_message("veil-on", "You still see Brume");
    browser.run("veil");
    browser.wait_for_message("veil-stays", "This site is always hidden");

    // Behind another page, its name is not in the list of the tabs.
    browser.open_tab(&news);
    wait_for_capture(&browser, true);
    let tab = "S.tabs.list[0]";
    assert_eq!(
        browser.get(&format!("[{tab}.veiled, {tab}.title, {tab}.url]")),
        json!([true, "", ""])
    );
    browser.run("previous-tab");
    assert!(!browser.is_captured());
    assert_eq!(browser.get(&format!("{tab}.title")), "My account");
    browser.close();
}

/// A question that Brume draws above a page has a window of its own, and so has its field.
#[test]
fn what_brume_draws_above_the_page_is_under_the_veil_too() {
    const ASKS: &str =
        "<title>Q</title><button onclick=\"setTimeout(() => prompt('Name?'))\">x</button>";
    let site = Site::start(&[("/", Page(ASKS))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--native"]);
    let page = browser.open(&site.url("/"));
    let ask = || {
        page.click("button");
        wait_until("the question and its field", || {
            browser.has_part("Written") && browser.captured_above_the_page().len() == 2
        });
    };
    ask();
    assert_eq!(browser.captured_above_the_page(), [true, true]);
    browser.run("veil");
    assert_eq!(browser.captured_above_the_page(), [false, false]);
    browser.press(&[], VK_ESCAPE, "!S.question");
    // The field was inside the window meanwhile.
    ask();
    assert_eq!(browser.captured_above_the_page(), [false, false]);
    browser.press(&[], VK_ESCAPE, "!S.question");

    browser.run("veil");
    wait_for_capture(&browser, true);
    ask();
    assert_eq!(browser.captured_above_the_page(), [true, true]);
    browser.press(&[], VK_ESCAPE, "!S.question");
    browser.close();
}
