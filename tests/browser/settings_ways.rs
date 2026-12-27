//! The arrows of the bar in the settings.

use std::{thread, time::Duration};

use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LEFT, VK_MENU, VK_RIGHT};

use crate::{
    harness::{Browser, devtools::Page, profile::Profile},
    motion::site,
    settings_pages::in_each_style,
};

/// Whether each one can be used.
const ARROWS: &str =
    "[...document.querySelectorAll('.toolbar-group:has(.forward-button) > .icon-button')]
    .slice(0, 2).map((one) => !one.disabled).join()";
const PAGE: &str = "(document.querySelector('.settings-head h1 span')?.textContent ?? 'home')";

#[track_caller]
fn is_at(interface: &Page, page: &str, arrows: &str) {
    interface.until(&format!("{PAGE} === '{page}'"));
    interface.until(&format!("{ARROWS} === '{arrows}'"));
}

fn side_button(interface: &Page, name: &str, buttons: u32) {
    for kind in ["mousePressed", "mouseReleased"] {
        interface.call(
            "Input.dispatchMouseEvent",
            json!({ "type": kind, "x": 700, "y": 500, "button": name, "buttons": buttons, "clickCount": 1 }),
        );
    }
}

fn open_card(browser: &Browser, name: &str) {
    let interface = browser.interface();
    interface.until("document.querySelector('.home-card[data-part]')");
    interface.click(&format!(".home-card[data-part={name}]"));
}

#[test]
fn the_arrows_go_through_the_settings_and_back_to_the_page() {
    let site = site();
    for settings in in_each_style(json!({})) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        browser.open(&site.url("/a"));
        browser.open_tab(&site.url("/b"));
        let from = browser.get("S.tabs.active");
        browser.run("settings");
        let interface = browser.interface();
        is_at(&interface, "home", "true,false");
        open_card(&browser, "look");
        is_at(&interface, "Appearance", "true,false");

        let back = ".icon-button:has(+ .forward-button)";
        let forward = ".forward-button";
        interface.click(back);
        is_at(&interface, "home", "true,true");
        interface.click(forward);
        is_at(&interface, "Appearance", "true,false");

        // The title leads to the first page too, and the arrows know it.
        interface.click(".settings-head h1 button");
        is_at(&interface, "home", "true,false");
        browser.press(&[VK_MENU], VK_LEFT, &format!("{PAGE} === 'Appearance'"));
        // An imitated Alt is lost while the window still handles the end of the one before.
        thread::sleep(Duration::from_millis(200));
        browser.press(&[VK_MENU], VK_RIGHT, &format!("{PAGE} === 'home'"));
        side_button(&interface, "back", 8);
        is_at(&interface, "Appearance", "true,true");
        side_button(&interface, "forward", 16);
        is_at(&interface, "home", "true,false");

        for page in ["Appearance", "home"] {
            interface.click(back);
            interface.until(&format!("{PAGE} === '{page}'"));
        }
        interface.click(back);
        browser.until(&format!("S.tabs.active === {from}"));
        browser.until("S.tabs.list.length === 2");
        browser.close();
    }
}
