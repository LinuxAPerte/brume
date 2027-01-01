//! The opening of Brume: the first one, and the first one of each version.

use std::{env, fs, path::Path, thread, time::Duration};

use serde_json::{Value, json};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_B;

use crate::{
    harness::profile::Profile,
    motion::{IS_QUIET, site},
    settings_pages::in_each_style,
};

/// It starts again at each opening until the interface has shown it once.
#[test]
fn the_first_opening_is_welcomed_once_and_a_key_ends_it() {
    for mut settings in in_each_style(json!({})) {
        settings["welcomed"] = json!(false);
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let interface = browser.interface();
        interface.until("document.querySelector('.arrival p')");
        assert_eq!(
            interface.eval("[document.querySelector('.arrival p').textContent, getComputedStyle(document.querySelector('.arrival')).pointerEvents]"),
            json!(["Welcome to Brume", "none"])
        );
        interface.until("document.activeElement.id === 'search-field' || document.activeElement.id === 'address-field'");
        browser.press(&[], VK_B, "true");
        interface.until("document.activeElement.value === 'b'");
        interface.until("!document.querySelector('.arrival')");
        browser.close();
        let browser = profile.start_with(&["--web"]);
        browser.until("S.tabs.list.length === 1");
        browser.interface().until(IS_QUIET);
        assert_eq!(
            browser
                .interface()
                .eval("document.querySelector('.arrival')"),
            Value::Null
        );
        browser.close();
    }
}

/// The file of 0.4.3 does not name a version, and the one of 0.4.4 will name it to the next one.
#[test]
fn each_new_version_arrives_once() {
    for (mut settings, arrived) in in_each_style(json!({})).into_iter().zip(["", "0.4.3"]) {
        settings["welcomed"] = json!(true);
        settings["arrived"] = json!(arrived);
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let interface = browser.interface();
        interface.until("document.querySelector('.arrival p')");
        assert_eq!(
            interface.eval("document.querySelector('.arrival p').textContent"),
            json!(format!("Brume {} is here", env!("CARGO_PKG_VERSION")))
        );
        // It leaves by itself.
        interface.until("!document.querySelector('.arrival')");
        browser.until("S.settings.arrived === S.settings.version");
        browser.close();
        let browser = profile.start_with(&["--web"]);
        browser.until("S.tabs.list.length === 1");
        browser.interface().until(IS_QUIET);
        let seen = browser
            .interface()
            .eval("document.querySelector('.arrival')");
        assert_eq!(seen, Value::Null);
        browser.close();
    }
}

/// The letter that the mist writes becomes the one of the page.
#[test]
fn the_letter_of_the_opening_lands_on_the_one_of_the_page() {
    for mut settings in in_each_style(json!({})) {
        settings["welcomed"] = json!(false);
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let interface = browser.interface();
        interface.until("document.querySelector('.arrival-letter')");
        let far = interface.eval(
            "(async () => {
               const letter = document.querySelector('.arrival-letter');
               const flight = () => letter.getAnimations().find((one) => one.effect.getKeyframes()[0].transform);
               while (!flight()) await new Promise(requestAnimationFrame);
               await flight().finished;
               const title = document.querySelector('.new-tab-logo'), image = title.querySelector('img').getBoundingClientRect();
               const [box, name] = [letter.getBoundingClientRect(), title.querySelector('span').getBoundingClientRect()];
               const line = title.getBoundingClientRect(), middle = line.top + line.height / 2;
               const wanted = image.width ? [image.left, image.top, image.width] : [name.left - 148, middle - 64, 128];
               return Math.max(...[box.left, box.top, box.width].map((length, index) => Math.abs(length - wanted[index])));
             })()",
        );
        assert!(far.as_f64().unwrap() < 1.0, "{far} pixels away");
        interface.until("!document.querySelector('.arrival')");
        let shown =
            interface.eval("getComputedStyle(document.querySelector('.new-tab-logo')).opacity");
        assert_eq!(shown, json!("1"));
        browser.close();
    }
}

/// A new Brume opens while the computer is busy: the page still opens after the letter.
#[test]
fn a_busy_computer_does_not_cut_the_opening() {
    let profile = Profile::new("", json!({ "welcomed": false }));
    let browser = profile.start_with(&["--web"]);
    let interface = browser.interface();
    interface.until("document.querySelector('.arrival')");
    let seen = interface.eval(
        "(async () => {
           const veil = document.querySelector('.arrival'), seen = [];
           new MutationObserver(() => seen.push(veil.className)).observe(veil, { attributeFilter: ['class'] });
           const busy = performance.now();
           while (performance.now() - busy < 900);
           while (veil.isConnected) await new Promise(requestAnimationFrame);
           return seen.at(-1);
         })()",
    );
    // `is-plain` comes first on a computer without a graphics card.
    assert!(
        seen.as_str().unwrap().ends_with("is-named is-open"),
        "{seen}"
    );
    browser.close();
}

/// The window takes its size, or says it twice, just after it appears: the opening starts again around its new middle.
#[test]
fn a_window_that_settles_does_not_cut_the_opening() {
    let site = site();
    let profile = Profile::new("", json!({ "welcomed": false }));
    let browser = profile.start_with(&["--web", &site.url("/a")]);
    browser.until("S.page.title === 'A'");
    let interface = browser.interface();
    interface.eval(
        "globalThis.frames = [], globalThis.ask = requestAnimationFrame;
         globalThis.requestAnimationFrame = (one) => frames.push(one); 0",
    );
    browser.run("new-tab");
    interface.until("document.querySelector('.arrival')");
    let middle = "parseFloat(document.querySelector('.arrival')?.style.getPropertyValue('--x'))";
    let first = interface.eval(middle);
    interface.eval("dispatchEvent(new Event('resize')); 0");
    browser.window().resize(900, 700);
    interface.until("innerWidth < 1000");
    interface.eval("globalThis.requestAnimationFrame = ask; frames.forEach((one) => ask(one)); 0");
    interface.until(&format!("{middle} < {first}"));
    interface.until("document.querySelector('.arrival.is-open')");
    interface.until("!document.querySelector('.arrival')");
    browser.close();
}

/// Without a graphics card, there is no mist to wait for: the letter, the text, then the page.
#[test]
fn the_opening_does_without_a_graphics_card() {
    let site = site();
    let profile = Profile::new("", json!({ "welcomed": false }));
    let browser = profile.start_with(&["--web", &site.url("/a")]);
    browser.until("S.page.title === 'A'");
    let interface = browser.interface();
    interface.eval("HTMLCanvasElement.prototype.getContext = () => null; 0");
    browser.run("new-tab");
    interface.until("document.querySelector('.arrival.is-plain p')");
    interface.until(
        "getComputedStyle(document.querySelector('.arrival-letter')).visibility === 'visible'",
    );
    interface.until("!document.querySelector('.arrival')");
    browser.close();
}

/// The user looks at a page of the web first.
#[test]
fn the_welcome_waits_for_the_first_page_of_brume() {
    let site = site();
    let profile = Profile::new("", json!({ "welcomed": false }));
    let browser = profile.start_with(&["--web", &site.url("/a")]);
    browser.until("S.page.title === 'A'");
    browser.interface().until(IS_QUIET);
    assert_eq!(browser.get("S.settings.welcomed"), json!(false));
    browser.run("new-tab");
    browser
        .interface()
        .until("document.querySelector('.arrival p')");
    browser.until("S.settings.welcomed");
    browser.close();
}

/// A bar of the system at the top or on the left of the screen does not push it a little further each time.
#[test]
fn the_window_comes_back_where_it_was() {
    let place = json!({ "x": 60, "y": 90, "width": 900, "height": 600, "maximized": false });
    let profile = Profile::new("", json!({ "window": place }));
    for _ in 0..2 {
        profile.start().close();
        let written = fs::read(profile.data().join("settings.json")).unwrap();
        let written: serde_json::Value = serde_json::from_slice(&written).unwrap();
        assert_eq!(written["window"], place);
    }
}

/// For the eye: a picture every quarter of a second, also in windows that are hard to fill.
#[test]
#[ignore = "only makes pictures"]
fn pictures_of_the_opening() {
    let folder = env::var_os("BRUME_PICTURES").expect("the folder of the pictures");
    let size = |width: u32, height: u32| json!({ "x": 0, "y": 0, "width": width, "height": height, "maximized": false });
    let mut maximized = size(900, 600);
    maximized["maximized"] = json!(true);
    let cases = [
        ("simple-light", "1", "normal", size(1400, 880)),
        ("cells-dark", "1", "normal", size(1400, 880)),
        ("simple-dark-small", "1", "normal", size(480, 360)),
        ("cells-light-small", "1", "normal", size(480, 360)),
        ("simple-dark-maximized", "1", "normal", maximized.clone()),
        ("cells-dark-maximized", "1.5", "large", maximized),
        ("cells-light-scaled", "1.25", "fine", size(1000, 900)),
        ("simple-light-plain", "1", "normal", size(1400, 880)),
        ("cells-dark-plain", "1", "normal", size(1400, 880)),
    ];
    for (name, scale, cell, window) in cases {
        let look: Vec<_> = name.split('-').collect();
        let settings = json!({
            "style": look[0], "theme": look[1], "welcomed": false, "window": window, "cellSize": cell,
        });
        let profile = Profile::new("", settings);
        let engine = if look.contains(&"plain") {
            "--disable-gpu"
        } else {
            ""
        };
        let browser = profile.start_with(&["--web", "--scale", scale, "--engine-options", engine]);
        let interface = browser.interface();
        interface.until("document.querySelector('.arrival')");
        for number in 0..17 {
            let path = Path::new(&folder).join(format!("{name}-{:04}.bmp", number * 250));
            fs::write(path, browser.picture()).unwrap();
            thread::sleep(Duration::from_millis(235));
        }
        browser.close();
    }
}
