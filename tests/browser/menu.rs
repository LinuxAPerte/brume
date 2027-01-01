//! The menu of the right click.

use std::{thread, time::Duration};

use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_ESCAPE};

use crate::{
    harness::{Browser, profile::Profile, wait_for, wait_until},
    server::{Answer::*, Site},
};

#[test]
fn the_menu_opens_under_the_mouse() {
    const SPOT: &str = "<title>S</title><p>Text</p>
        <div id=spot style='position: fixed; left: 200px; top: 150px; width: 2px; height: 2px'>";
    let site = Site::start(&[("/s", Page(SPOT))]);
    for scale in ["1", "1.5", "2"] {
        // The size of the window is kept: a new one follows the scale.
        let profile = Profile::new("", json!({}));
        let browser = profile.start_scaled(scale);
        if browser.is_native() {
            opens_in_the_drawn_bars(&browser, &site.url("/s"), scale.parse().unwrap());
            browser.close();
            continue;
        }
        browser.open(&site.url("/s")).right_click("#spot");
        let interface = browser.interface();
        interface.until("document.querySelector('[role=menu]')");
        let distance = interface.eval(
            "(async () => {
               const element = document.querySelector('[role=menu]');
               await Promise.all(element.getAnimations().map((opening) => opening.finished));
               // The page starts after the border.
               const content = document.getElementById('content');
               const page = content.getBoundingClientRect();
               const menu = element.getBoundingClientRect();
               return Math.hypot(
                   menu.x - page.x - content.clientLeft - 201,
                   menu.y - page.y - content.clientTop - 151,
               );
             })()",
        );
        assert!(distance.as_f64().unwrap() < 2.0, "{scale}: {distance}");
        browser.close();
    }
}

/// The place is in pixels of the window, from the mouse to the menu.
#[track_caller]
fn opens_in_the_drawn_bars(browser: &Browser, address: &str, scale: f64) {
    // The page starts at the left of the window: the menu has room on the smallest screens.
    browser.set("tabLayout", json!("horizontal"));
    browser.open(address);
    let bar = browser.part("Address").expect("the address");
    let bottom = bar["area"][1].as_i64().unwrap() + bar["area"][3].as_i64().unwrap();
    let (x, y) = (60.0 * scale, bottom as f64 + 80.0 * scale);
    browser.right_click_at(x as i32, y as i32);
    let menu = wait_for("the menu", || browser.part("MenuFrame"));
    let (left, top) = (&menu["area"][0], &menu["area"][1]);
    let distance = f64::hypot(left.as_f64().unwrap() - x, top.as_f64().unwrap() - y);
    assert!(distance < 2.0 * scale, "{scale}: {distance}");
}

const LINKS: &str = "<title>L</title><p>Text</p>
    <p><a id=page href=/b>page</a>
    <p><a id=mail href='mailto:ada@site.test'>mail</a>
    <p><a id=script href='javascript:void 0'>script</a>
    <p><img id=file src=/i width=20 height=20>
    <p><img id=written width=20 height=20
        src='data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7'>";

/// Texts of the menu opened on an element.
fn entries(browser: &Browser, address: &str, selector: &str) -> String {
    browser.page(address).right_click(selector);
    if browser.is_native() {
        browser.until("S.menu");
        wait_until("the menu", || browser.has_part("MenuFrame"));
        let texts = browser.names_of("MenuLine(").join("\n");
        browser.send("menu", json!({ "command": null }));
        browser.until("!S.menu");
        assert!(!browser.has_part("MenuFrame"));
        return texts;
    }
    browser.until("S.menu && document.querySelector('[role=menu]')");
    let texts = "document.querySelector('[role=menu]').innerText";
    let texts = browser.interface().eval(texts).to_string();
    browser.send("menu", json!({ "command": null }));
    browser.until("!S.menu");
    texts
}

#[test]
fn the_menu_only_opens_pages_and_images() {
    let site = Site::start(&[
        ("/l", Page(LINKS)),
        ("/b", Page("<title>B</title>")),
        ("/i", Image),
    ]);
    let profile = Profile::new("", json!({ "language": "english" }));
    let browser = profile.start();
    let address = site.url("/l");
    browser.open(&address);
    for (selector, open) in [("#page", "Open in new tab"), ("#file", "new tab")] {
        let texts = entries(&browser, &address, selector);
        assert!(texts.contains(open), "{selector}: {texts}");
        // Bubbles only exist on Linux.
        assert!(!texts.contains("bubble"), "{selector}: {texts}");
    }
    // These contents belong to the page: nobody else may receive them.
    for selector in ["#mail", "#script", "#written"] {
        let texts = entries(&browser, &address, selector);
        assert!(!texts.contains("new tab"), "{selector}: {texts}");
        assert!(!texts.contains("background"), "{selector}: {texts}");
    }

    browser.page(&address).right_click("#page");
    browser.until("S.menu");
    let command = json!({ "image": false, "background": false });
    browser.send("open-from-menu", command);
    browser.loaded(&site.url("/b"));
    assert_eq!(browser.get("S.tabs.list.length"), 2);
    browser.close();
}

/// Text, start and end of the selection of the field that has the keyboard.
const FIELD: &str = "(({ value, selectionStart: start, selectionEnd: end }) => [value, start, end])
    (document.activeElement)";

fn choose_in_menu(browser: &Browser, field: &str, command: &str) {
    let interface = browser.interface();
    interface.right_click(field);
    browser.until("S.menu && document.activeElement.closest('[role=menu]')");
    // Longer than what a field waits before it forgets its text.
    thread::sleep(Duration::from_millis(200));
    interface.eval(&format!(
        "[...document.querySelectorAll('.menu-item')]
           .find((item) => item.textContent === '{command}').click()"
    ));
    browser.until("!S.menu");
}

#[test]
fn the_menu_of_a_field_acts_on_its_text() {
    const LOCKED: &str = "<title>L</title><script>setTimeout(() => prompt('Name', ''))</script>";
    let site = Site::start(&[("/a", Page("<title>A</title>text")), ("/l", Page(LOCKED))]);
    let profile = Profile::new("", json!({}));
    // The fields of the drawn bars are the ones of Windows, which has its own menu for them.
    let browser = profile.start_with(&["--web"]);
    let interface = browser.interface();
    let page = browser.open(&site.url("/a"));

    browser.run("focus-address");
    browser.until("document.hasFocus() && document.activeElement.id === 'address-field'");
    interface.type_text("wordy");
    choose_in_menu(&browser, "#address-field", "Undo");
    browser.until(&format!(
        "{FIELD}[0] !== 'wordy' && document.activeElement.id === 'address-field'"
    ));
    interface.eval("document.activeElement.select()");
    interface.type_text("word");
    choose_in_menu(&browser, "#address-field", "Select all");
    browser.until(&format!("String({FIELD}) === 'word,0,4'"));
    // An empty field has no suggestion above the page, and keeps the keyboard.
    interface.eval("document.activeElement.select()");
    interface.type_text("w");
    browser.until("V.typed?.text === 'w'");
    browser.press(&[], VK_BACK, "V.typed?.text === ''");
    thread::sleep(Duration::from_millis(200));
    browser.until(&format!(
        "document.hasFocus() && String({FIELD}) === ',0,0'"
    ));
    browser.press(&[], VK_ESCAPE, "!V.typed");
    browser.press(
        &[],
        VK_ESCAPE,
        "document.activeElement.id !== 'address-field'",
    );
    page.until("document.hasFocus()");

    // The menu does not close what holds the field.
    browser.send("navigate", json!({ "input": site.url("/l") }));
    browser.until("S.question && document.activeElement.matches('input')");
    interface.type_text("Ada");
    choose_in_menu(&browser, "[role=dialog] input", "Select all");
    browser.until(&format!("S.question && String({FIELD}) === 'Ada,0,3'"));
    browser.press(&[], VK_ESCAPE, "!S.question");
    browser.close();
}

#[test]
fn a_selection_is_shortened_but_not_its_link() {
    const LONG: &str = "<title>L</title><a id=link>words</a><p id=long></p><script>
        link.href = '/b?' + 'a'.repeat(20_000);
        long.textContent = 'word '.repeat(200_000);
        getSelection().selectAllChildren(document.body)</script>";
    let site = Site::start(&[("/l", Page(LONG))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/l")).right_click("#link");
    browser.until("S.menu?.target.selection?.length < 20_000");
    browser.until("S.menu.target.link.endsWith('a'.repeat(20_000))");
    browser.send("menu", json!({ "command": null }));
    browser.close();
}

#[test]
fn a_link_of_a_frame_opens_from_the_menu() {
    // The same computer has two names, which are two sites.
    const PAGE: &str = "<title>P</title><script>
        addEventListener('message', () => { document.title = 'ready' });
        const frame = document.createElement('iframe');
        frame.src = `http://localhost:${location.port}/frame`;
        document.documentElement.append(frame)</script>";
    const FRAME: &str = "<a style='position: fixed; inset: 0'>Link</a><script>
        document.querySelector('a').href = `http://127.0.0.1:${location.port}/b`;
        // The engine ignores the mouse before a frame is drawn.
        requestAnimationFrame(() => requestAnimationFrame(() => parent.postMessage('', '*')))</script>";
    let site = Site::start(&[
        ("/p", Page(PAGE)),
        ("/frame", Page(FRAME)),
        ("/b", Page("<title>B</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/p"));
    browser.until("S.page.title === 'ready'");
    page.right_click("iframe");
    let link = site.url("/b");
    browser.until(&format!("S.menu?.target.link === '{link}'"));
    let command = json!({ "image": false, "background": false });
    browser.send("open-from-menu", command);
    browser.loaded(&link);
    assert_eq!(browser.get("S.tabs.list.length"), 2);
    browser.close();
}
