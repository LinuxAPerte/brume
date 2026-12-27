//! What moves in the interface: a tab under the mouse, and the change of theme or style.

use serde_json::{Value, json};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_B;

use crate::{
    harness::{Browser, devtools, profile::Profile},
    server::{Answer::Page, Site},
    settings_pages::{in_each_style, open_settings},
};

const TITLES: &str = "S.tabs.list.map((tab) => tab.title).join()";
/// Moved by the style sheets with the scroll, not by the time.
pub const IS_QUIET: &str = "document.getAnimations().every((animation) =>
    animation.playState !== 'running' || animation.timeline instanceof ScrollTimeline)";

pub fn site() -> Site {
    Site::start(&[
        ("/a", Page("<title>A</title>")),
        ("/b", Page("<title>B</title>")),
        ("/c", Page("<title>C</title>")),
    ])
}

fn mouse(interface: &devtools::Page, kind: &str, [x, y]: [f64; 2]) {
    let (button, buttons) = match kind {
        "mouseReleased" => ("left", 0),
        _ => ("left", 1),
    };
    interface.call(
        "Input.dispatchMouseEvent",
        json!({ "type": kind, "x": x, "y": y, "button": button, "buttons": buttons, "clickCount": 1 }),
    );
    // The engine puts together the movements between two frames.
    interface.eval(
        "new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(1))))",
    );
}

/// The middle of a tab as it is seen, its movement included, and its size along the list.
fn seen(interface: &devtools::Page, id: &Value, is_vertical: bool) -> ([f64; 2], f64) {
    let shown = interface.eval(&format!(
        "(() => {{ const box = document.querySelector('.frame > :is(.sidebar, .tab-strip) [data-tab=\"{id}\"]').getBoundingClientRect();
           return [box.x + box.width / 2, box.y + box.height / 2, box.width, box.height]; }})()"
    ));
    let value = |index: usize| shown[index].as_f64().unwrap();
    ([value(0), value(1)], value(2 + usize::from(is_vertical)))
}

pub fn three_tabs(browser: &Browser, site: &Site) -> Value {
    browser.open(&site.url("/a"));
    browser.open_tab(&site.url("/b"));
    browser.open_tab(&site.url("/c"));
    browser.until(&format!("{TITLES} === 'A,B,C'"));
    browser.interface().until(IS_QUIET);
    browser.get("S.tabs.list.map((tab) => tab.id)")
}

#[test]
fn the_held_tab_follows_the_mouse_and_the_others_make_room() {
    let site = site();
    for layout in ["vertical", "horizontal"] {
        for settings in in_each_style(json!({ "tabLayout": layout })) {
            let is_vertical = layout == "vertical";
            let axis = usize::from(is_vertical);
            let profile = Profile::new("", settings);
            let browser = profile.start_with(&["--web"]);
            let ids = three_tabs(&browser, &site);
            let interface = browser.interface();
            let (start, size) = seen(&interface, &ids[0], is_vertical);
            let (second, _) = seen(&interface, &ids[1], is_vertical);
            let at = |shift: f64| {
                let mut place = start;
                place[axis] += shift;
                place
            };

            mouse(&interface, "mousePressed", start);
            // Before the half of its neighbour, only the held tab moves.
            for shift in [0.2, 0.3, 0.4] {
                mouse(&interface, "mouseMoved", at(size * shift));
                let (now, _) = seen(&interface, &ids[0], is_vertical);
                assert!(
                    (now[axis] - at(size * shift)[axis]).abs() < 1.5,
                    "{layout}: {now:?}"
                );
            }
            assert_eq!(browser.get(TITLES), "A,B,C");

            // After it, the neighbour takes the place while the tab is still held.
            mouse(&interface, "mouseMoved", at(size * 0.7));
            browser.until(&format!("{TITLES} === 'B,A,C'"));
            interface.until(IS_QUIET);
            let (now, _) = seen(&interface, &ids[0], is_vertical);
            assert!(
                (now[axis] - at(size * 0.7)[axis]).abs() < 1.5,
                "{layout}: {now:?}"
            );
            let (moved, _) = seen(&interface, &ids[1], is_vertical);
            assert!(
                (moved[axis] - start[axis]).abs() < 1.5,
                "{layout}: {moved:?}"
            );

            // It never leaves the list, and comes back the same way.
            mouse(&interface, "mouseMoved", at(size * 9.0));
            browser.until(&format!("{TITLES} === 'B,C,A'"));
            mouse(&interface, "mouseMoved", at(size * 0.9));
            browser.until(&format!("{TITLES} === 'B,A,C'"));

            mouse(&interface, "mouseReleased", at(size * 0.9));
            interface.until(IS_QUIET);
            let (last, _) = seen(&interface, &ids[0], is_vertical);
            assert!(
                (last[axis] - second[axis]).abs() < 1.5,
                "{layout}: {last:?}"
            );
            interface.until("!document.querySelector('[data-held]')");
            assert_eq!(browser.get(TITLES), "B,A,C");
            browser.close();
        }
    }
}

#[test]
fn a_tab_that_closes_under_the_mouse_lets_the_others_live() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--web"]);
    let ids = three_tabs(&browser, &site);
    let interface = browser.interface();
    let (start, size) = seen(&interface, &ids[2], true);
    mouse(&interface, "mousePressed", start);
    mouse(&interface, "mouseMoved", [start[0], start[1] - size * 0.3]);
    browser.send("close-tab", json!({ "id": ids[2] }));
    browser.until(&format!("{TITLES} === 'A,B'"));
    mouse(&interface, "mouseMoved", [start[0], start[1] - size * 2.0]);
    mouse(&interface, "mouseReleased", start);
    assert_eq!(browser.get(TITLES), "A,B");
    interface.until("!document.querySelector('[data-held]')");
    browser.close();
}

#[test]
fn another_theme_opens_in_a_circle() {
    for settings in in_each_style(json!({ "theme": "light" })) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let interface = open_settings(&browser, "Appearance");
        interface.until(IS_QUIET);
        interface.eval(
            "globalThis.circles = 0; const animate = Element.prototype.animate;
             Element.prototype.animate = function (frames, timing) {
               if (timing.pseudoElement === '::view-transition-new(root)') circles += 1;
               return animate.call(this, frames, timing);
             }; 1",
        );
        for (theme, is_dark, circles) in [("dark", true, 1), ("light", false, 2)] {
            interface.click(&format!(
                "[aria-labelledby=\"theme-label\"] label:nth-child({})",
                1 + usize::from(is_dark)
            ));
            browser.until(&format!("S.settings.theme === '{theme}'"));
            interface.until(&format!(
                "matchMedia('(prefers-color-scheme: dark)').matches === {is_dark}"
            ));
            interface.until(&format!("circles === {circles}"));
            interface.until(IS_QUIET);
        }
        browser.close();
    }
}

/// The next tab comes under the mouse, which has not moved.
#[test]
fn two_quick_clicks_on_the_cross_close_two_tabs() {
    let site = site();
    for layout in ["vertical", "horizontal"] {
        for settings in in_each_style(json!({ "tabLayout": layout })) {
            let profile = Profile::new("", settings);
            let browser = profile.start_with(&["--web"]);
            let ids = three_tabs(&browser, &site);
            browser.send("select-tab", json!({ "id": ids[0] }));
            let interface = browser.interface();
            interface.until("document.querySelector('.tab.is-active .tab-close')");
            interface.until(IS_QUIET);
            let cross = interface.eval(
                "(() => { const box = document.querySelector('.tab.is-active .tab-close').getBoundingClientRect();
                   return [box.x + box.width / 2, box.y + box.height / 2]; })()",
            );
            let place = [0, 1].map(|index| cross[index].as_f64().unwrap());
            for rest in ["B,C", "C"] {
                for kind in ["mousePressed", "mouseReleased"] {
                    mouse(&interface, kind, place);
                }
                browser.until(&format!("{TITLES} === '{rest}'"));
            }
            browser.close();
        }
    }
}

#[test]
fn a_tab_in_the_card_of_a_group_can_be_chosen() {
    let site = site();
    for settings in in_each_style(json!({ "sidebarCollapsed": true })) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let ids = three_tabs(&browser, &site);
        browser.send(
            "group",
            json!({ "action": "new", "tab": ids[0], "name": "Sea" }),
        );
        browser.until("S.tabs.groups.length === 1");
        let group = browser.get("S.tabs.groups[0].id");
        browser.send(
            "group",
            json!({ "action": "fold", "id": group, "folded": true }),
        );
        let interface = browser.interface();
        interface.until("document.querySelector('.group-head .group-tiles, .group-tiles')");
        interface.eval("(() => { const head = document.querySelector('.group-head'); head.onpointerenter({ currentTarget: head }); return 0; })()");
        interface.until("document.querySelector('.group-card .tab')");
        interface.click(".group-card .tab");
        browser.until(&format!("S.tabs.active === {}", ids[0]));
        browser.close();
    }
}

/// The engine gives no click to a page that it draws twice, as it does for the circle.
#[test]
fn a_click_during_the_circle_is_not_lost() {
    let site = site();
    for settings in in_each_style(json!({ "theme": "light" })) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        browser.open(&site.url("/a"));
        let tab = browser.get("S.tabs.active");
        let interface = open_settings(&browser, "Appearance");
        interface.until(IS_QUIET);
        for wait in [0, 20, 60, 120, 250, 400] {
            for place in [2, 1] {
                interface.click(&format!(
                    "[aria-labelledby=\"theme-label\"] label:nth-child({place})"
                ));
                std::thread::sleep(std::time::Duration::from_millis(wait));
            }
            println!("{wait} ms");
            interface.until(IS_QUIET);
            browser.until("S.settings.theme === 'light'");
        }
        // What answers as soon as the button is down.
        interface.click("[aria-labelledby=\"theme-label\"] label:nth-child(2)");
        interface.click(&format!(".frame > .sidebar [data-tab=\"{tab}\"]"));
        browser.until(&format!(
            "S.tabs.active === {tab} && S.settings.theme === 'dark'"
        ));
        browser.close();
    }
}

/// The press does what it does the rest of the time, on the drawing of a button and on what only shows under the mouse too.
#[test]
fn each_press_during_the_circle_goes_where_it_was_meant() {
    let site = site();
    for settings in in_each_style(json!({ "theme": "light" })) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let ids = three_tabs(&browser, &site);
        let interface = open_settings(&browser, "Appearance");
        let open_circle = |place| {
            interface.until(IS_QUIET);
            interface.click(&format!(
                "[aria-labelledby=\"theme-label\"] label:nth-child({place})"
            ));
        };
        interface.until("document.querySelector('.tab.is-active .tab-close')");
        let cross = interface.eval(&format!(
            "(() => {{ const middle = (one) => {{ const box = document.querySelector(one).getBoundingClientRect();
                 return [box.x + box.width / 2, box.y + box.height / 2]; }};
               return [middle('.tab.is-active .tab-close')[0], middle('[data-tab=\"{}\"]')[1]]; }})()",
            ids[0]
        ));
        let cross = [0, 1].map(|index| cross[index].as_f64().unwrap());
        let has = |id: &Value| format!("S.tabs.list.some((tab) => tab.id === {id})");

        open_circle(2);
        for kind in ["mouseMoved", "mousePressed", "mouseReleased"] {
            mouse(&interface, kind, cross);
        }
        browser.until(&format!("!{}", has(&ids[0])));
        open_circle(1);
        interface.middle_click(&format!(".frame > .sidebar [data-tab=\"{}\"]", ids[1]));
        browser.until(&format!("!{}", has(&ids[1])));
        open_circle(2);
        interface.click("#address input");
        interface.until("document.activeElement.closest('#address')");
        open_circle(1);
        interface.click("#menu-button svg");
        interface.until("document.querySelector('[role=menu]')");
        assert_eq!(browser.get(&has(&ids[2])), true);
        assert_eq!(browser.get("S.page.kind"), "settings");
        browser.close();
    }
}

/// The drawn sprites keep their steps, and never end.
#[test]
fn everything_glides_without_jerks() {
    for settings in in_each_style(json!({ "theme": "light" })) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let interface = browser.interface();
        interface.eval(
            "globalThis.moved = {}; const look = () => {
               for (const one of document.getAnimations()) {
                 const { easing, iterations, duration } = one.effect.getTiming();
                 const all = [easing, ...one.effect.getKeyframes().map((frame) => frame.easing)].join(' ');
                 if (iterations !== Infinity && !(one.timeline instanceof ScrollTimeline))
                   moved[one.animationName ?? one.transitionProperty ?? one.effect.pseudoElement ?? 'code'] = [all, duration];
               }
               requestAnimationFrame(look);
             }; look(); 1",
        );
        let interface = open_settings(&browser, "Appearance");
        interface.until(IS_QUIET);
        interface.click("[aria-labelledby=\"theme-label\"] label:nth-child(2)");
        interface.until("moved['::view-transition-new(root)']");
        interface.until(IS_QUIET);
        interface
            .click(".toolbar [data-menu], .tab-strip [data-menu], button[aria-haspopup=\"menu\"]");
        interface.until("document.querySelector('.menu') && moved.appear");
        let moved = interface.eval("moved");
        for (name, value) in moved.as_object().unwrap() {
            let (easing, duration) = (value[0].as_str().unwrap(), value[1].as_f64().unwrap());
            assert!(!easing.contains("steps"), "{name} goes by jerks: {easing}");
            assert!(duration <= 260.0, "{name} lasts {duration} ms");
        }
        assert!(moved["rise"].is_array(), "{moved}");
        browser.close();
    }
}

#[test]
fn a_closed_tab_fades_where_it_was() {
    for settings in in_each_style(json!({})) {
        let site = site();
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let ids = three_tabs(&browser, &site);
        let interface = browser.interface();
        let place = "(one) => { const box = one.getBoundingClientRect(); return [box.x, box.y, box.width, box.height].map(Math.round).join(); }";
        interface.eval(&format!(
            "globalThis.gone = []; const place = {place};
             globalThis.former = place(document.querySelector('.frame [data-tab=\"{}\"]'));
             new MutationObserver((list) => {{ for (const {{ addedNodes }} of list) for (const one of addedNodes)
               if (one.dataset?.gone === '') gone.push([one.offsetWidth + ',' + one.offsetHeight, place(one), getComputedStyle(one).pointerEvents, one.inert]);
             }}).observe(document.body, {{ childList: true, subtree: true }}); 1",
            ids[1]
        ));
        browser.post("close-tab", json!({ "id": ids[1] }));
        interface.until("gone.length === 1");
        assert_eq!(
            interface.eval("[gone[0][1] === former, gone[0][2], gone[0][3]]"),
            json!([true, "none", true]),
            "{}",
            interface.eval("JSON.stringify([former, gone])")
        );
        assert_eq!(
            interface.eval("document.querySelectorAll('.frame [data-tab]').length"),
            2
        );
        interface.until("!document.querySelector('[data-gone]')");
        browser.close();
    }
}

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

/// The bars that Brume draws itself let the page of the interface go once nothing is there.
#[test]
fn what_fades_is_not_used_any_more() {
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--web"]);
    let interface = browser.interface();
    interface.eval("FILES['panels.js'].openPanel('downloads', {}); 0");
    interface.until("document.querySelector('.popover')");
    interface.until(IS_QUIET);
    let after = interface.eval(
        "(async () => {
           const used = [], host = chrome.webview, post = host.postMessage.bind(host);
           host.postMessage = (message) => { if (message.cmd === 'used') used.push(message.used); post(message); };
           FILES['bridge.js'].change({ panel: null });
           await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
           return [document.querySelectorAll('[data-gone]').length, used];
         })()",
    );
    assert_eq!(after, json!([1, [false]]));
    browser.close();
}
