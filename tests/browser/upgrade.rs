//! What a user keeps doing after an update, with the installers that people have.

use std::{env, fs, path::PathBuf, process::Command, time::Duration};

use serde_json::json;

use crate::{
    harness::{Browser, devtools, profile::Profile},
    settings_pages::is_simple,
};

fn install(profile: &Profile, setup: &str) {
    let done = Command::new(PathBuf::from(setup))
        .args(["--quiet", "--places"])
        .arg(profile.places())
        .status();
    assert!(done.unwrap().success(), "{setup}");
}

/// Goes to a card of the settings, down the page if it has to, and presses it.
fn open_card(interface: &devtools::Page, index: usize) {
    interface.until("document.querySelectorAll('.home-card').length === 12");
    if index > 6 {
        let wheel = json!({ "type": "mouseWheel", "x": 700, "y": 500, "deltaX": 0, "deltaY": 900 });
        interface.call("Input.dispatchMouseEvent", wheel);
        std::thread::sleep(Duration::from_millis(400));
    }
    interface.click(&format!(":nth-child({index} of .home-card)"));
    interface.until("document.querySelector('.settings-head h1 button')");
}

fn use_every_page(browser: &Browser) {
    // The fast bars have no page of their own until the settings open.
    if !browser.has_page_of_the_interface() || browser.get("S.page?.kind") != "settings" {
        browser.run("settings");
    }
    let interface = browser.interface();
    for index in 1..=12 {
        open_card(&interface, index);
        interface.click(".settings-head h1 button");
    }
    open_card(&interface, 1);
    let former = browser.get("S.settings.style");
    // The order in which they are offered.
    let choose = |name: &str, place: usize| {
        interface.click(&format!(
            ":nth-child({place} of label:has(input[name={name}]))"
        ));
    };
    for (place, theme) in [(1, "light"), (2, "dark")] {
        choose("theme", place);
        browser.until(&format!("S.settings.theme === '{theme}'"));
    }
    let (place, other) = if is_simple(browser) {
        (2, "cells")
    } else {
        (1, "simple")
    };
    choose("style", place);
    browser.until(&format!("S.settings.style === '{other}'"));
    // The page stays open, and the styles before 0.4.2 did not have the same.
    browser.set("style", former);
    interface.click(".settings-head h1 button");
    open_card(&interface, 2);
}

/// `BRUME_SETUPS` has the paths of the installers, from the oldest one, separated by `;`. The last one is tried.
#[test]
#[ignore = "needs the installers that people have"]
fn the_settings_still_work_after_the_updates() {
    let setups = env::var("BRUME_SETUPS").expect("the paths of the installers");
    for (style, fast_bars) in [("simple", false), ("simple", true), ("cells", false)] {
        let settings = json!({ "style": style, "fastBars": fast_bars, "theme": "dark" });
        let profile = Profile::new("", settings);
        let setups: Vec<_> = setups.split(';').collect();
        for (index, setup) in setups.iter().enumerate() {
            install(&profile, setup);
            println!("{style}, fast bars: {fast_bars}, {setup}");
            let browser = profile.start();
            if index + 1 < setups.len() {
                browser.run("settings");
            } else {
                use_every_page(&browser);
            }
            browser.close();
        }
    }
}

/// `BRUME_SETUPS` has the path of one installer, older than the version that everybody can download.
#[test]
#[ignore = "asks GitHub for the version that people have"]
fn the_published_version_is_found_and_installed() {
    let setup = env::var("BRUME_SETUPS").expect("the path of an older installer");
    let settings = json!({ "style": "cells", "updateCheck": true });
    let profile = Profile::new("", settings);
    install(&profile, &setup);
    let former = fs::read(profile.installed()).unwrap();
    let mut browser = profile.start();
    browser.until("S.update.phase === 'found'");
    let version = browser.get("S.update.version");
    browser.interface().allow(".update-card .is-primary");
    browser.until("S.update.phase === 'ready'");
    assert!(fs::read(profile.installed()).unwrap() == former);
    browser.interface().allow(".update-card .is-primary");
    browser.wait_for_new_engine();
    assert!(fs::read(profile.installed()).unwrap() != former);
    println!("{version} is installed and open");
    browser.run("settings");
    browser.until("document.querySelectorAll('.home-card').length === 12");
    browser.close();
}
