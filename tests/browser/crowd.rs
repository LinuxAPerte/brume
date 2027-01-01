//! The bars with many tabs, and in small windows.

use std::{fs, path::Path, thread, time::Duration};

use serde_json::json;

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{Answer, Site},
    settings_pages::{PAGES, in_each_style, is_simple, show},
};

const PAGE: Answer = Answer::Page("<title>Lamp by the sea</title><p>lamp</p>");

/// The names of what can be pressed and is out of the window, on one side or the other.
pub const OUTSIDE: &str = "[...document.querySelectorAll('button, input, select, a[href]')].filter((one) => {
    const { left, right, width, height } = one.getBoundingClientRect();
    return width && height && one.checkVisibility({ visibilityProperty: true, opacityProperty: true })
        && !one.closest('.visually-hidden') && (left < -1 || right > innerWidth + 1);
}).map((one) => `${one.id || one.className || one.name} ${one.innerText || one.ariaLabel || ''}`)";

fn picture(browser: &Browser, name: &str) {
    if let Some(folder) = std::env::var_os("BRUME_PICTURES") {
        // The end of what moves.
        thread::sleep(Duration::from_millis(600));
        fs::write(
            Path::new(&folder).join(format!("{name}.bmp")),
            browser.picture(),
        )
        .unwrap();
    }
}

#[test]
fn everything_stays_in_a_small_window() {
    let site = Site::start(&[("/a", PAGE), ("/b", PAGE), ("/c", PAGE)]);
    for (scale, language) in [("1", "french"), ("1.5", "english"), ("2", "french")] {
        let settings = json!({
            "style": "simple", "language": language,
            "window": { "x": 0, "y": 0, "width": 480, "height": 360, "maximized": false },
        });
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--scale", scale]);
        let interface = browser.interface();
        let check = |name: &str| {
            picture(&browser, &format!("small-{scale}-{name}"));
            assert_eq!(interface.eval(OUTSIDE), json!([]), "{name} at {scale}");
        };
        check("new-tab");
        browser.open(&site.url("/a"));
        for path in ["/b", "/c"] {
            browser.open_tab(&site.url(path));
        }
        let tab = browser.get("S.tabs.active");
        browser.send(
            "group",
            json!({ "action": "new", "tab": tab, "name": "Week-end" }),
        );
        interface.until("document.querySelector('.group-head')");
        check("page");
        browser.run("palette");
        interface.until("document.querySelector('.palette input')");
        check("palette");
        interface.eval("document.querySelector('.backdrop').onpointerdown({})");
        browser.set("sidebarCollapsed", json!(true));
        interface.until("document.querySelector('.sidebar.is-collapsed')");
        check("narrow");
        for button in ["site-button", "downloads-button"] {
            interface.eval(&format!("document.getElementById('{button}').click()"));
            interface.until("document.querySelector('.popover')");
            let sides = "(() => { const { left, right } = document.querySelector('.popover').getBoundingClientRect(); return left >= 0 && right <= innerWidth; })()";
            assert_eq!(interface.eval(sides), true, "{button} at {scale}");
            check(button);
            interface.eval("document.querySelector('.backdrop').onpointerdown({})");
            interface.until("!document.querySelector('.popover')");
        }
        interface.eval("document.getElementById('menu-button').click()");
        interface.until("document.querySelector('.menu')");
        check("menu");
        let overview = "[...document.querySelectorAll('.menu button')].find((one) => one.querySelector('[href=\"#icon-grid\"]'))";
        interface.eval(&format!("{overview}.click()"));
        interface.until("document.querySelector('.overview')");
        check("overview");
        interface.eval("document.querySelector('.overview').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); 0");
        interface.until("!document.querySelector('.overview')");
        browser.run("settings");
        for page in PAGES {
            show(&interface, page);
            check(&format!("settings-{page}"));
            if page != "home" {
                interface.click(".settings-body h1 button");
                interface.until("document.querySelector('.settings-page.is-home .home-card')");
            }
        }
        browser.close();
    }
}

#[test]
fn tabs_of_one_site_can_be_grouped_at_once() {
    let site = Site::start(&[("/a", PAGE)]);
    for settings in in_each_style(json!({ "memorySaver": "economical", "language": "english" })) {
        let profile = Profile::new("", settings);
        let browser = profile.start();
        browser.open(&site.url("/a"));
        let open = |from: usize, to: usize| {
            for index in from..to {
                let host = if index % 4 == 0 {
                    "localhost"
                } else {
                    "127.0.0.1"
                };
                let address = site.url(&format!("/a?{index}")).replace("127.0.0.1", host);
                let input = json!({ "input": address, "newTab": true, "background": true });
                browser.post("navigate", input);
            }
            browser.until(&format!("S.tabs.list.length === {to}"));
        };
        open(1, 20);
        assert!(browser.get("S.tabs.possible").is_null());
        open(20, 22);
        assert_eq!(
            browser.get("S.tabs.possible"),
            json!({ "groups": 2, "tabs": 22 })
        );
        let interface = browser.interface();
        interface
        .until("document.querySelector('.possible p')?.innerText.replaceAll('\\u00a0', ' ') === '22 tabs can go in 2 groups'");
        // A refusal lasts until there are many more tabs.
        interface.click(".possible .icon-button");
        browser.until("S.tabs.possible === null");
        open(22, 34);
        browser.until("S.tabs.possible?.tabs === 34");
        interface.until("document.querySelector('.possible .button')");
        if !is_simple(&browser) {
            // Pixel also has it over every tab.
            interface.click(".find-all");
            interface.until("document.querySelector('.overview header .button:not(.is-primary)')");
            interface.click(".overview header .button:not(.is-primary)");
        } else {
            interface.click(".possible .button");
        }
        browser.until("S.tabs.groups.length === 2 && S.tabs.possible === null");
        assert_eq!(browser.get("S.tabs.list.length"), 34);
        assert_eq!(
            browser.get("S.tabs.list.filter((tab) => tab.group === null).length"),
            0
        );
        browser.close();
    }
}

/// From the press to the picture, in thousandths of a second: the middle one of twenty, and the longest.
const SWITCH: &str = "(async () => {
    const { state, send } = FILES['bridge.js'];
    const frame = () => new Promise((done) => requestAnimationFrame(() => setTimeout(done)));
    const times = [];
    for (let turn = 0; turn < 20; turn++) {
        const tabs = state.tabs.list;
        const { id } = tabs[(turn * 37) % tabs.length];
        const start = performance.now();
        send('select-tab', { id });
        while (state.tabs.active !== id) await new Promise((done) => setTimeout(done, 1));
        await frame();
        times.push(performance.now() - start);
        await new Promise((done) => setTimeout(done, 60));
    }
    times.sort((a, b) => a - b);
    return [times[10], times[19]].map(Math.round);
})()";

/// Time between two pictures while the list goes up and down.
const SCROLL: &str = "(async () => {
    const list = [...document.querySelectorAll('.sidebar *')].find((one) => one.scrollHeight > one.clientHeight + 99
        && ['auto', 'scroll'].includes(getComputedStyle(one).overflowY));
    if (!list) return 'nothing to scroll';
    const times = [];
    let last = await new Promise(requestAnimationFrame);
    for (let turn = 0; turn < 120; turn++) {
        list.scrollTop += turn < 60 ? 80 : -80;
        const now = await new Promise(requestAnimationFrame);
        times.push(now - last);
        last = now;
    }
    times.sort((a, b) => a - b);
    return [times[60], times[119]].map((time) => Math.round(time * 10) / 10);
})()";

#[test]
#[ignore = "only measures"]
fn two_hundred_tabs() {
    let site = Site::start(&[("/a", PAGE)]);
    for style in ["cells", "simple"] {
        let settings =
            json!({ "style": style, "memorySaver": "economical", "sidebarCollapsed": false });
        let profile = Profile::new("", settings);
        let browser = profile.start();
        let interface = browser.interface();
        browser.open(&site.url("/a"));
        let mut open = 1;
        for wanted in [10, 70, 200] {
            while open < wanted {
                open += 1;
                let input = site.url(&format!("/a?{open}"));
                browser.post(
                    "navigate",
                    json!({ "input": input, "newTab": true, "background": true }),
                );
            }
            wait_until("the tabs", || {
                browser.get("S.tabs.list.length") == json!(wanted)
            });
            println!(
                "MEASURE {style}, {wanted} tabs: switch {} ms, scroll {} ms",
                interface.eval(SWITCH),
                interface.eval(SCROLL)
            );
        }
        if style == "simple" {
            let opening = "(async () => { const start = performance.now(); document.getElementById('overview-button').click();
                while (!document.querySelector('.overview')) await new Promise((done) => setTimeout(done, 1));
                await new Promise((done) => requestAnimationFrame(() => setTimeout(done)));
                return Math.round(performance.now() - start); })()";
            println!("MEASURE every tab: {} ms", interface.eval(opening));
            picture(&browser, "two-hundred");
        }
        browser.kill();
    }
}
