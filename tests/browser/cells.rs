//! What only the style in cells has: the size of its cells, its letters and the icons of the sites. And for both styles,
//! the tabs that were closed.

use serde_json::{Value, json};

use crate::{
    harness::{Browser, profile::Profile},
    server::{Answer, Site},
    settings_pages::{in_each_style, open_settings},
};

const CELLS: [&str; 2] = ["--style", "pixel"];
const PAGE: Answer = Answer::Page("<title>Lamp</title><p>lamp</p>");
const ICON: &str = "<title>Tide</title><script>
    const drawing = Object.assign(document.createElement('canvas'), { width: 64, height: 64 }), pen = drawing.getContext('2d');
    pen.fillStyle = '#d02060'; pen.fillRect(8, 8, 48, 48);
    document.head.append(Object.assign(document.createElement('link'), { rel: 'icon', href: drawing.toDataURL() }));
    </script>";

/// Chooses with a click, on the page of the settings.
fn choose(browser: &Browser, choice: &str, value: &str) {
    // The tools of the engine do not count with its zoom to press the mouse.
    browser.interface().eval(&format!(
        "document.querySelector('[data-choice={choice}] [data-value={value}] input').click()"
    ));
}

#[test]
fn the_cells_the_letters_and_the_icons_change_at_once_and_stay() {
    let site = Site::start(&[("/a", Answer::Page(ICON))]);
    let profile = Profile::new("", json!({ "language": "english" }));
    let browser = profile.start_with(&CELLS);
    browser.open(&site.url("/a"));
    browser.until("S.tabs.list.some((tab) => tab.icon)");
    let interface = open_settings(&browser, "Appearance");
    let measure = "(() => {
        const side = (one) => Math.round(one.getBoundingClientRect().width * devicePixelRatio);
        const icon = document.querySelector('.tabs .site-icon[src*=\"icons/tabs\"]');
        return [side(document.querySelector('.new-tab .icon')), side(icon), icon.src.includes('?cells='),
            getComputedStyle(document.querySelector('.find-tab')).fontFamily.split(',')[0]]; })()";
    let shows = |icon: u32, in_cells: bool, letters: &str| {
        let wanted = json!([icon, icon, in_cells, format!("\"{letters}\"")]);
        interface.until(&format!(
            "JSON.stringify({measure}) === JSON.stringify({wanted}) && document.querySelector('.tabs .site-icon[src*=\"icons/tabs\"]').naturalWidth"
        ));
    };
    shows(24, true, "Atkinson Hyperlegible Next");
    choose(&browser, "cells", "large");
    shows(36, true, "Atkinson Hyperlegible Next");
    choose(&browser, "letters", "cells");
    shows(36, true, "Departure Mono");
    choose(&browser, "cells", "fine");
    shows(24, true, "Departure Mono");
    choose(&browser, "site-icons", "original");
    shows(24, false, "Departure Mono");
    browser.close();

    let browser = profile.start_with(&CELLS);
    let kept = "[S.settings.cellSize, S.settings.letters, S.settings.siteIcons]";
    assert_eq!(browser.get(kept), json!(["fine", "cells", "original"]));
    // The simple style has none of it.
    browser.set("cellSize", json!("large"));
    browser.set("style", json!("simple"));
    browser.interface().until(
        "getComputedStyle(document.documentElement).getPropertyValue('--cell') === `${1 / devicePixelRatio}px`
            && getComputedStyle(document.querySelector('.find-tab')).fontFamily.startsWith('\"Segoe UI')",
    );
    browser.close();
}

/// With large cells, the engine shows the whole interface larger: the page has to follow its bars.
#[test]
fn the_page_stays_between_the_bars_with_any_size_of_the_cells() {
    let site = Site::start(&[("/a", PAGE)]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&CELLS);
    let page = browser.open(&site.url("/a"));
    let interface = browser.interface();
    for (size, larger) in [("large", 1.2), ("fine", 1.0), ("normal", 1.0)] {
        browser.set("cellSize", json!(size));
        let sides = "(() => { const box = document.getElementById('content').getBoundingClientRect();
            const line = parseFloat(getComputedStyle(document.getElementById('content')).borderLeftWidth);
            return [box.width - 2 * line, box.height - 2 * line].map((side) => Math.round(side * devicePixelRatio)); })()";
        let ratio = "devicePixelRatio";
        // The two views are not told at the same time.
        let is_same = || {
            let told = interface.eval(sides);
            let real = page.eval(&format!(
                "[innerWidth, innerHeight].map((side) => Math.round(side * {ratio}))"
            ));
            let near = |index: usize| {
                (told[index].as_f64().unwrap() - real[index].as_f64().unwrap()).abs() <= 2.0
            };
            near(0) && near(1)
        };
        crate::harness::wait_until("the page fills its place", is_same);
        let scale = interface.eval(ratio).as_f64().unwrap() / page.eval(ratio).as_f64().unwrap();
        assert!((scale - larger).abs() < 0.01, "{size}: {scale}");
        // The mouse of Windows presses what is under it.
        let middle = interface.eval(
            "(() => { const box = document.querySelector('.find-tab').getBoundingClientRect();
                return [(box.left + box.width / 2) / innerWidth, (box.top + box.height / 2) / innerHeight]; })()",
        );
        browser.click_window(middle[0].as_f64().unwrap(), middle[1].as_f64().unwrap());
        interface.until("document.querySelector('.palette')");
        interface.eval("document.querySelector('.palette-field input').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))");
        interface.until("!document.querySelector('.palette')");
    }
    browser.close();
}

#[test]
fn the_search_finds_the_tabs_that_were_closed() {
    let site = Site::start(&[("/a", PAGE), ("/b", Answer::Page(ICON))]);
    for settings in in_each_style(json!({ "language": "english" })) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        browser.open(&site.url("/a"));
        browser.open_tab(&site.url("/b"));
        browser.until("S.tabs.list.some((tab) => tab.icon)");
        browser.run("close-tab");
        browser.until("S.tabs.closedToday.length === 1");
        let interface = browser.interface();
        interface.click(".find-tab");
        interface.until("document.querySelector('.palette-field input')");
        let look_for = |text: &str| {
            interface.eval(&format!(
                "{{ const field = document.querySelector('.palette-field input'); field.value = '{text}';
                   field.dispatchEvent(new Event('input', {{ bubbles: true }})); }}"
            ))
        };
        // Its address is not written there, but finds it. What is written instead does not.
        look_for("127.0.0.1");
        interface.until("[...document.querySelectorAll('.palette .result-group')].some((part) => part.innerText.startsWith('Closed today'))");
        look_for("closed at");
        interface.until("document.querySelectorAll('.palette .result').length === 1");
        look_for("tide");
        interface.until("document.querySelector('.palette .result-place')");
        let shown = interface.eval("document.querySelector('.palette .result-group').innerText");
        let shown = shown.as_str().unwrap();
        assert!(shown.starts_with("Closed today"), "{shown}");
        assert!(shown.contains("Closed at "), "{shown}");
        interface.eval("document.querySelector('.palette .result').click()");
        browser.until("S.page.url?.endsWith('/b') && S.tabs.closedToday.length === 0");
        browser.close();
        // Nothing about it is written.
        let browser = profile.start_with(&["--web"]);
        assert_eq!(browser.get("S.tabs.closedToday"), json!([]));
        browser.close();
    }
}

#[test]
fn a_forgotten_tab_closes_only_when_the_user_asked_for_it() {
    let site = Site::start(&[("/a", PAGE), ("/b", PAGE), ("/c", PAGE)]);
    let profile = Profile::new("", json!({ "style": "simple", "language": "english" }));
    let options = ["--web", "--sleep-after", "1,1", "--forget-after", "2"];
    let browser = profile.start_with(&options);
    let paths = "S.tabs.list.filter((tab) => tab.kind === 'page').map((tab) => tab.url.split('/').at(-1)).sort()";
    browser.open(&site.url("/a"));
    let pinned = browser.get("S.tabs.active");
    browser.send("group", json!({ "action": "pin", "tab": pinned }));
    browser.open_tab(&site.url("/b"));
    browser.open_tab(&site.url("/c"));
    // Asleep for much longer than the time after which they would be closed.
    browser.until("S.tabs.list.filter((tab) => tab.sleep === 'closed').length === 2");
    std::thread::sleep(std::time::Duration::from_secs(4));
    let opened: Value = browser.get("S.tabs.closedToday.length");
    assert_eq!(opened, 0);

    open_settings(&browser, "Tabs");
    choose(&browser, "forgotten", "week");
    browser.until("S.settings.closeForgotten === 'week'");
    browser.until("S.tabs.closedToday.some((tab) => tab.url.endsWith('/b'))");
    assert_eq!(browser.get(&format!("{paths}.includes('a')")), true);
    browser.close();
    let browser = profile.start();
    assert_eq!(browser.get("S.settings.closeForgotten"), "week");
    browser.close();
}

#[test]
fn a_tab_that_was_never_seen_or_that_stays_awake_is_not_forgotten() {
    let site = Site::start(&[("/a", PAGE), ("/b", PAGE), ("/c", PAGE), ("/d", PAGE)]);
    for settings in in_each_style(json!({
        "keepGroups": true, "closeForgotten": "week", "awakeSites": ["localhost"],
    })) {
        let profile = Profile::new("", settings);
        let browser = profile.start();
        browser.open(&site.url("/a"));
        let first = browser.get("S.tabs.active");
        browser.send(
            "group",
            json!({ "action": "new", "tab": first, "name": "Sea" }),
        );
        browser.until("S.tabs.groups.length === 1");
        let group = browser.get("S.tabs.groups[0].id");
        browser.open_tab(&site.url("/b"));
        let second = browser.get("S.tabs.active");
        browser.send(
            "group",
            json!({ "action": "move", "tab": second, "group": group }),
        );
        browser.until("S.tabs.list.filter((tab) => tab.group !== null).length === 2");
        browser.close();

        let options = ["--web", "--sleep-after", "1,1", "--forget-after", "3"];
        let browser = profile.start_with(&options);
        browser.until("S.tabs.kept.length === 1");
        browser.send("group", json!({ "action": "resume", "index": 0 }));
        browser.until("S.page?.url.endsWith('/a') && !S.page.loading");
        browser.open_tab(&site.url_of("localhost", "/c"));
        browser.open_tab(&site.url("/d"));
        // The one that was seen goes, long after the time of the others.
        browser.until("S.tabs.closedToday.some((tab) => tab.url.endsWith('/a'))");
        std::thread::sleep(std::time::Duration::from_secs(3));
        let left = "S.tabs.list.filter((tab) => tab.kind === 'page').map((tab) => tab.url.split('/').at(-1)).sort().join()";
        assert_eq!(browser.get(left), "b,c,d");
        browser.close();
    }
}

#[test]
fn no_page_of_the_settings_is_wider_than_its_place() {
    let profile = Profile::new("", json!({ "language": "french" }));
    for scale in ["1", "2"] {
        let browser = profile.start_with(&["--style", "pixel", "--scale", scale]);
        browser.run("settings");
        let interface = browser.interface();
        for (size, letters) in ["fine", "normal", "large"]
            .into_iter()
            .flat_map(|size| ["readable", "cells"].map(|letters| (size, letters)))
        {
            browser.set("cellSize", json!(size));
            browser.set("letters", json!(letters));
            for index in 0..12 {
                interface.until("document.querySelectorAll('.home-card').length === 12");
                interface.eval(&format!(
                    "document.querySelectorAll('.home-card')[{index}].click()"
                ));
                interface.until("document.querySelector('.settings-head h1 button')");
                let wide = interface.eval(
                    "[document.documentElement, document.querySelector('.settings-page')]
                       .filter((part) => part.scrollWidth > part.clientWidth + 1).length",
                );
                let page = interface.eval("document.querySelector('.settings-head').innerText");
                assert_eq!(wide, 0, "{page} {size} {letters} {scale}");
                interface.eval("document.querySelector('.settings-head h1 button').click()");
            }
        }
        browser.close();
    }
}
