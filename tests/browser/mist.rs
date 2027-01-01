//! The mist at the bottom of the new tab, which lives as long as somebody looks at it.

use std::{cell::Cell, iter::zip, thread, time::Duration};

use serde_json::json;

use crate::{
    harness::{devtools, profile::Profile},
    motion::{IS_QUIET, site},
    settings_pages::{in_each_style, is_simple},
};

/// Where the two layers of the mist are, and how much of them is seen.
const MIST: &str = "['::before', '::after'].flatMap((layer) => {
    const { transform, opacity } = getComputedStyle(document.querySelector('.coast'), layer);
    return [...transform.matchAll(/[-\\d.]+/g), [opacity]].map(([part]) => Number(part));
})";

fn mist_moves(interface: &devtools::Page) -> bool {
    let before = interface.eval(MIST);
    thread::sleep(Duration::from_millis(900));
    interface.eval(MIST) != before
}

#[test]
fn the_mist_of_the_new_tab_moves_slowly() {
    for theme in ["light", "dark"] {
        let profile = Profile::new("", json!({ "style": "simple", "theme": theme }));
        let browser = profile.start_with(&["--web"]);
        let interface = browser.interface();
        interface.until("document.querySelector('.new-tab-page .coast')");
        if !is_simple(&browser) {
            assert!(!mist_moves(&interface), "`BRUME_OPTIONS` chose Pixel");
            return browser.close();
        }
        let bottom = || {
            let clip = "[innerWidth - 400, innerHeight - 220]";
            let [x, y] = [0, 1].map(|side| interface.eval(&format!("{clip}[{side}]")));
            let clip = json!({ "x": x, "y": y, "width": 300, "height": 200, "scale": 1 });
            interface.call("Page.captureScreenshot", json!({ "clip": clip }))["data"].clone()
        };
        let (before, picture) = (interface.eval(MIST), bottom());
        thread::sleep(Duration::from_secs(3));
        let after = interface.eval(MIST);
        assert_ne!(picture, bottom(), "{theme}: what is seen changes");
        // Six numbers for the place of a layer, then its opacity. The fifth is how far the wind took it: enough to be seen.
        for (index, (from, to)) in
            zip(before.as_array().unwrap(), after.as_array().unwrap()).enumerate()
        {
            let change = (from.as_f64().unwrap() - to.as_f64().unwrap()).abs();
            let range = match index {
                4 => 20.0..=70.0,
                11 => 50.0..=160.0,
                _ => 0.0..=0.2,
            };
            assert!(range.contains(&change), "{theme}: {before} then {after}");
        }
        // The engine has nothing to follow at each frame of the screen.
        interface.until(IS_QUIET);
        browser.close();
    }
}

#[test]
fn the_mist_of_the_new_tab_stops_when_nothing_may_move() {
    let site = site();
    let profile = Profile::new("", json!({ "style": "simple" }));
    let browser = profile.start_with(&["--web"]);
    let interface = browser.interface();
    interface.until("document.querySelector('.new-tab-page .coast')");
    if !is_simple(&browser) {
        assert!(!mist_moves(&interface), "`BRUME_OPTIONS` chose Pixel");
        return browser.close();
    }
    // On a slow computer, all this takes longer than the time after which nobody is there.
    let x = Cell::new(400);
    let point = || {
        x.set(x.get() + 1);
        let place = json!({ "type": "mouseMoved", "x": x.get(), "y": 400 });
        interface.call("Input.dispatchMouseEvent", place);
    };
    let change = |state: &str| {
        interface.eval(&format!(
            "(() => {{ const {{ state, change }} = FILES['bridge.js']; {state}; change({{}}); return 0; }})()"
        ));
    };
    let prefer = |value: &str| {
        let feature = json!({ "name": "prefers-reduced-motion", "value": value });
        interface.call(
            "Emulation.setEmulatedMedia",
            json!({ "features": [feature] }),
        );
    };
    let (still, moving) = (
        |why: &str| assert!(!mist_moves(&interface), "{why}"),
        |why: &str| {
            point();
            assert!(mist_moves(&interface), "after {why}");
        },
    );
    moving("the start");

    prefer("reduce");
    still("the user reduces the animations");
    prefer("no-preference");
    moving("reduced animations");

    change("state.settings.savesEnergy = true");
    still("Windows saves the battery");
    change("state.settings.savesEnergy = false");
    moving("the saving of the battery");

    interface.eval("document.body.insertAdjacentHTML('beforeend', '<i class=arrival></i>'); 0");
    still("the opening ends on this page");
    interface.eval("document.querySelector('.arrival').remove(); 0");
    moving("the opening");

    change("state.window.focused = false");
    still("another window is used");
    change("state.window.focused = true");
    moving("another window");

    browser.send("window", json!({ "action": "minimize" }));
    interface.until("document.visibilityState === 'hidden'");
    still("the window is minimized");
    assert_eq!(browser.start_again(None), Some(0));
    interface.until("document.visibilityState === 'visible'");
    browser.until("S.window.focused");
    moving("a minimized window");

    // The mist waits for the page, and goes on from there.
    browser.open_tab(&site.url("/a"));
    assert!(interface.eval("document.querySelector('.coast')").is_null());
    browser.run("new-tab");
    interface.until("document.querySelector('.new-tab-page .coast')");
    assert_ne!(interface.eval(&format!("{MIST}[4]")), 0, "it goes on");
    moving("another tab");

    thread::sleep(Duration::from_secs(16));
    assert!(mist_moves(&interface), "it is looked at without a gesture");
    interface.eval(
        "(() => { const now = performance.now.bind(performance); performance.now = () => now() + 45_000; return 0; })()",
    );
    still("nobody is there");
    moving("a rest");
    browser.close();
}

/// Only the new tab of the simple style is alive.
#[test]
fn the_other_hills_do_not_move() {
    for settings in in_each_style(json!({})) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let interface = browser.interface();
        if is_simple(&browser) {
            browser.send("navigate", json!({ "input": "http://127.0.0.1:1/" }));
            interface.until("document.querySelector('.problem h1')");
        }
        interface.until("document.querySelector('.coast')");
        assert!(!mist_moves(&interface));
        browser.close();
    }
}
