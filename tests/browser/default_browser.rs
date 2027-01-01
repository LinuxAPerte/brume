//! Brume as the browser of the computer. A file stands for Windows, whose page is never opened here.

use std::fs;

use serde_json::json;

use crate::{
    harness::{profile::Profile, wait_until},
    server::{Answer, Site},
    settings_pages::{in_each_style, open_settings},
};

const OFFER: &str = "document.querySelector('.is-offer')";

#[test]
fn it_is_proposed_once_after_some_days_and_never_the_first_one() {
    for (settings, accepts) in in_each_style(json!({})).into_iter().zip([true, false]) {
        let profile = Profile::new("", settings);
        let page = profile.data().join("page-of-windows");
        let options = ["--web", "--default-browser", page.to_str().unwrap()];
        let written = || fs::read_to_string(&page).unwrap_or_default();
        let another_day = || {
            let path = profile.data().join("settings.json");
            let mut settings: serde_json::Value =
                serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
            settings["lastDay"] = json!(1);
            fs::write(&path, settings.to_string()).unwrap();
        };
        for day in 1..=5 {
            // Several openings of one day count once.
            for _ in 0..2 {
                let browser = profile.start_with(&options);
                browser.until(&format!("S.settings.days === {}", day.min(4)));
                browser.until("S.settings.defaultBrowser === false && S.vault");
                let interface = browser.interface();
                if browser.get("S.offer") != json!(null) {
                    assert_eq!((day, written().as_str()), (4, ""), "not at this moment");
                    interface.until(OFFER);
                    if accepts {
                        interface.allow(".is-offer .is-primary");
                        wait_until("the page of Windows is asked", || written() == "asked");
                    } else {
                        interface.click(".is-offer .button:not(.is-primary)");
                    }
                    interface.until(&format!("{OFFER} === null"));
                }
                browser.close();
            }
            another_day();
        }
        assert_eq!(written(), if accepts { "asked" } else { "" });
    }
}

#[test]
fn the_settings_say_what_windows_knows() {
    for settings in in_each_style(json!({})) {
        let profile = Profile::new("", settings);
        // This copy is not installed: there is nothing to choose.
        let browser = profile.start_with(&["--web"]);
        let interface = open_settings(&browser, "system");
        interface.until("document.querySelector('[data-choice=language]')");
        assert_eq!(browser.get("S.settings.defaultBrowser"), json!(null));
        assert_eq!(
            interface.eval("document.getElementById('default-browser-detail')"),
            json!(null)
        );
        browser.close();

        let page = profile.data().join("page-of-windows");
        let options = ["--web", "--default-browser", page.to_str().unwrap()];
        let browser = profile.start_with(&options);
        let interface = open_settings(&browser, "system");
        let button = ".option:has(#default-browser-detail) .button";
        interface.until(&format!("document.querySelector('{button}')"));
        interface.click(button);
        wait_until("the page of Windows is asked", || {
            fs::read_to_string(&page).is_ok_and(|text| text == "asked")
        });
        browser.close();

        fs::write(&page, "chosen").unwrap();
        let browser = profile.start_with(&options);
        let interface = open_settings(&browser, "system");
        interface.until("document.getElementById('default-browser-detail')");
        browser.until("S.settings.defaultBrowser === true");
        interface.until(&format!("!document.querySelector('{button}')"));
        browser.close();
    }
}

#[test]
fn a_link_of_another_program_opens_in_the_window_that_is_there() {
    let site = Site::start(&[("/a", Answer::Page("<title>Lamp</title>"))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let address = site.url("/a?one two\" --native");
    assert_eq!(browser.start_with_link(&address), Some(0));
    browser.until("S.tabs.list.length === 2 && S.page?.url?.includes('/a?one')");
    browser.close();
}
