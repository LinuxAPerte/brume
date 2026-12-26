use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{Answer::*, Site},
};

/// Opens what has the keyboard, then closes it: the page gets the keyboard back.
fn open_and_close(browser: &Browser, address: &str) {
    let ctrl = &[VK_CONTROL];
    if browser.is_native() {
        browser.hold(ctrl, VK_L, || {
            browser.page(address).until("!document.hasFocus()");
        });
        browser.type_in_bars("a", "a");
        // The address of the page comes back first.
        browser.press(&[], VK_ESCAPE, "true");
        wait_until("the end of the list", || browser.typed().is_none());
        escape(browser, address);
        for (key, part) in [(VK_D, "FormFrame"), (VK_J, "ListFrame"), (VK_F, "Find")] {
            browser.hold(ctrl, key, || wait_until(part, || browser.has_part(part)));
            if part == "Find" {
                browser.type_keys("word");
                browser.until("S.page.found?.join() === '1,1'");
            }
            escape(browser, address);
            assert!(!browser.has_part(part), "{part}");
        }
        return;
    }
    browser.press(ctrl, VK_L, "document.activeElement.id === 'address-field'");
    escape(browser, address);
    browser.press(ctrl, VK_K, "V.panel?.name === 'palette'");
    escape(browser, address);
    browser.press(ctrl, VK_D, "V.panel?.name === 'bookmark'");
    escape(browser, address);
    browser.press(ctrl, VK_J, "V.panel?.name === 'downloads'");
    escape(browser, address);
    browser.press(ctrl, VK_F, "document.activeElement.id === 'find-field'");
    browser.interface().type_text("word");
    browser.until("S.page.found?.join() === '1,1'");
    escape(browser, address);
}

/// Closes the panel that has the keyboard, which goes back to the page.
fn escape(browser: &Browser, address: &str) {
    if browser.is_native() {
        browser.press(&[], VK_ESCAPE, "true");
        return browser.page(address).until("document.hasFocus()");
    }
    let key = json!({ "type": "rawKeyDown", "key": "Escape", "windowsVirtualKeyCode": 27 });
    browser.interface().call("Input.dispatchKeyEvent", key);
    browser.until("!V.panel && !V.find");
    browser.page(address).until("document.hasFocus()");
}

#[test]
fn shortcuts_work_from_a_page() {
    let site = Site::start(&[
        ("/a", Page("<title>A</title><p>word</p>")),
        ("/b", Page("<title>B</title>")),
    ]);
    let (a, b) = (site.url("/a"), site.url("/b"));
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&a);

    let ctrl = &[VK_CONTROL];
    browser.press(
        ctrl,
        VK_T,
        "S.tabs.list.length === 2 && S.page.kind === 'new-tab'",
    );
    browser.open(&b);
    browser.press(
        ctrl,
        VK_W,
        "S.tabs.list.length === 1 && S.page.title === 'A'",
    );
    browser.press(&[VK_CONTROL, VK_SHIFT], VK_T, "S.tabs.list.length === 2");
    browser.loaded(&b);
    browser.press(ctrl, VK_TAB, "S.page.title === 'A'");
    browser.press(&[VK_CONTROL, VK_SHIFT], VK_TAB, "S.page.title === 'B'");
    browser.press(ctrl, VK_1, "S.page.title === 'A'");

    open_and_close(&browser, &a);
    browser.until("S.page.found === null");

    browser.press(ctrl, VK_ADD, "S.page.zoom === 110");
    browser.press(ctrl, VK_SUBTRACT, "S.page.zoom === 100");
    browser.press(ctrl, VK_SUBTRACT, "S.page.zoom === 90");
    browser.press(ctrl, VK_0, "S.page.zoom === 100");
    browser.press(&[], VK_F11, "S.window.fullscreen");
    browser.press(&[], VK_F11, "!S.window.fullscreen");

    for (modifiers, key) in [(&ctrl[..], VK_R), (&[], VK_F5)] {
        let before = site.count("/a");
        browser.loaded(&a).eval("window.isFormer = true");
        browser.hold(modifiers, key, || {
            wait_until("the page is asked again", || site.count("/a") > before);
        });
        // The engine can take two requests for the same page, a few milliseconds apart, for one.
        browser
            .page(&a)
            .until("!window.isFormer && document.readyState === 'complete'");
        browser.loaded(&a);
    }
    browser.open(&b);
    browser.press(&[VK_MENU], VK_LEFT, "S.page.title === 'A'");
    browser.press(&[VK_MENU], VK_RIGHT, "S.page.title === 'B'");
    browser.press(ctrl, VK_OEM_COMMA, "S.page.kind === 'settings'");
    browser.close();
}
