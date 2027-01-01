//! The glass of the simple style: how clear it is, what is written on it, and when it is full.

use serde_json::json;

use super::{fill, fold, rest, with_scene};
use crate::{
    harness::{Browser, profile::Profile},
    server::{Answer::Page, Site},
    settings_pages::open_settings,
};

/// The lowest contrast between what a menu says and what is behind it, above pages of the hardest colours, for a line that
/// is under the mouse or not.
const WORST: &str = "(() => {
    const numbers = (text) => text.match(/[\\d.]+/g).map(Number);
    const over = ([r, g, b, part = 1], behind) => [r, g, b].map((one, index) => one * part + behind[index] * (1 - part));
    const light = (colour) => {
        const [r, g, b] = colour.map((one) => (one / 255 <= 0.04045 ? one / 255 / 12.92 : ((one / 255 + 0.055) / 1.055) ** 2.4));
        return 0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05;
    };
    const contrast = (one, other) => Math.max(light(one), light(other)) / Math.min(light(one), light(other));
    const menu = document.querySelector('.menu');
    const probe = menu.appendChild(document.createElement('i'));
    const colour = (value) => { probe.style.color = value; return numbers(getComputedStyle(probe).color); };
    const inks = ['var(--ink)', 'var(--ink-soft)'].map(colour);
    const hover = colour('var(--hover)');
    probe.remove();
    const sheets = getComputedStyle(menu).backgroundImage.match(/rgba?\\([^)]*\\)/g).map(numbers);
    const pages = [0, 255].flatMap((r) => [0, 255].flatMap((g) => [0, 255].map((b) => [r, g, b])));
    const all = pages.flatMap((page) => sheets.flatMap((sheet) => {
        const ground = over(sheet, page);
        return [ground, over(hover, ground)].flatMap((behind) => inks.map((ink) => contrast(ink, behind)));
    }));
    return Math.min(...all);
})()";

fn start(profile: &Profile) -> Browser<'_> {
    profile.start_with(&["--style", "simple", "--web"])
}

#[test]
fn a_menu_can_be_read_above_any_page() {
    let site = Site::start(&[("/a", Page("<title>a</title>a"))]);
    let profile = Profile::new("", json!({}));
    let browser = start(&profile);
    browser.open(&site.url("/a"));
    let interface = browser.interface();
    for theme in ["light", "dark"] {
        browser.set("theme", json!(theme));
        interface.until(&format!(
            "matchMedia('(prefers-color-scheme: {theme})').matches"
        ));
        for tint in [0, 100] {
            browser.set("glass", json!(tint));
            interface.until(&format!(
                "document.documentElement.style.getPropertyValue('--tinted') === '{}'",
                tint / 100
            ));
            interface.click("#menu-button");
            interface.until("document.querySelector('.menu')");
            let worst = interface.eval(WORST).as_f64().unwrap();
            println!("{theme}, {tint}: {worst:.2}");
            assert!(worst >= 4.5, "{theme}, {tint}: {worst:.2}");
            interface.eval("document.querySelector('.backdrop').onpointerdown({})");
            interface.until("!document.querySelector('.menu')");
        }
    }
    browser.close();
}

#[test]
fn the_glass_is_chosen_with_the_keyboard_and_kept() {
    let profile = Profile::new("", json!({}));
    let browser = start(&profile);
    let interface = open_settings(&browser, "Appearance");
    assert_eq!(
        interface.eval("document.getElementById('glass').value"),
        "100"
    );
    interface.eval("document.getElementById('glass').focus()");
    for kind in ["rawKeyDown", "keyUp"] {
        let home =
            json!({ "type": kind, "key": "Home", "code": "Home", "windowsVirtualKeyCode": 36 });
        interface.call("Input.dispatchKeyEvent", home);
    }
    browser.until("S.settings.glass === 0");
    browser.close();
    let browser = start(&profile);
    browser.until("S.settings.glass === 0");
    let tinted = "document.documentElement.style.getPropertyValue('--tinted')";
    assert_eq!(browser.interface().eval(tinted), "0");
    browser.close();
}

#[test]
fn the_glass_is_full_for_who_asks_for_less_of_it() {
    let profile = Profile::new("", json!({ "glass": 0 }));
    let browser = start(&profile);
    let interface = browser.interface();
    let is_solid = "document.documentElement.hasAttribute('data-solid')";
    for (feature, value) in [
        ("prefers-reduced-transparency", "reduce"),
        ("prefers-contrast", "more"),
        ("forced-colors", "active"),
    ] {
        let asked = json!({ "features": [{ "name": feature, "value": value }] });
        interface.call("Emulation.setEmulatedMedia", asked);
        interface.until(is_solid);
        interface.click("#menu-button");
        interface.until("document.querySelector('.menu')");
        let is_seen_through =
            "getComputedStyle(document.querySelector('.menu')).backgroundImage.includes('rgba(')";
        assert_eq!(interface.eval(is_seen_through), false, "{feature}");
        if feature == "forced-colors" {
            let look = "(() => { const { backgroundColor, borderTopWidth } = getComputedStyle(document.querySelector('.menu'));
                return [backgroundColor.startsWith('rgb('), borderTopWidth]; })()";
            assert_eq!(interface.eval(look), json!([true, "1px"]));
        }
        interface.eval("document.querySelector('.backdrop').onpointerdown({})");
        interface.call("Emulation.setEmulatedMedia", json!({ "features": [] }));
        interface.until(&format!("!{is_solid}"));
    }
    browser.close();
}

#[test]
#[ignore = "only makes pictures"]
fn the_glass_as_it_is() {
    for theme in ["dark", "light"] {
        with_scene(json!({ "theme": theme }), |scene| {
            let interface = scene.browser.interface();
            let close = "document.querySelector('.backdrop').onpointerdown({})";
            fill(scene);
            rest(scene);
            fold(scene, &["À lire", "Maison"]);
            scene.show("cotesauvage");
            interface.eval("document.getElementById('site-button').click()");
            interface.until("document.querySelector('.site-panel')");
            scene.save(&format!("{theme}-site"));
            interface.eval(close);
            let address = scene.browser.get("S.page.url");
            let page = scene.browser.page(address.as_str().unwrap());
            page.right_click("h1");
            interface.until("document.querySelector('.menu')");
            scene.save(&format!("{theme}-page-menu"));
            interface.eval(close);
            interface.eval(
                "(() => { const pages = ['Côte sauvage', 'Nouvel onglet'].map((title, step) => ({ title, address: '', step: -1 - step }));
                FILES['bridge.js'].change({ panel: { name: 'visits', isBack: true, pages } });
                document.querySelector('.sidebar').classList.add('takes-link'); })(); 0",
            );
            scene.save(&format!("{theme}-visits"));
            interface.eval("document.querySelector('.takes-link').classList.remove('takes-link')");
            interface.eval(close);
            let offer = |shown: &str| {
                interface.eval(&format!(
                    "FILES['bridge.js'].state.offer = {shown}; FILES['bridge.js'].change({{}}); 0"
                ))
            };
            offer("{ kind: 'stay', site: 'cotesauvage.example' }");
            scene.save(&format!("{theme}-offer"));
            offer("null");
            scene.browser.set("tabLayout", json!("horizontal"));
            scene.save(&format!("{theme}-top"));
            scene.browser.set("tabLayout", json!("vertical"));
            scene.browser.run("new-tab");
            interface.until("document.querySelector('.search')");
            interface.eval(
                "(() => { const { state, change } = FILES['bridge.js'];
                state.tabs.kept = state.tabs.groups.slice(0, 3).map(({ name, colour }) => ({ name, colour, count: 6,
                    titles: ['Deux jours au bout du ponton', '124 logements pour ce week-end', 'Le tour des dunes'] }));
                change({}); })(); 0",
            );
            scene.save(&format!("{theme}-kept"));
            interface.eval(
                "(() => { const { state, change } = FILES['bridge.js'];
                state.page = { ...state.page, kind: 'page', url: 'https://faux.example/', problem: { kind: 'phishing', address: 'https://faux.example/' } };
                change({ risk: `${state.page.tab} https://faux.example/` }); })(); 0",
            );
            scene.save(&format!("{theme}-warning"));
            interface.eval(
                "(() => { const { state, change } = FILES['bridge.js'];
                state.page = { ...state.page, kind: 'new-tab', problem: null }; change({}); })(); 0",
            );
            offer("{ kind: 'reopen', count: 12 }");
            scene.save(&format!("{theme}-offer-home"));
            offer("null");
            scene.show("cotesauvage");
            interface.eval("document.getElementById('menu-button').click()");
            for feature in ["prefers-reduced-transparency", "forced-colors"] {
                let value = if feature == "forced-colors" {
                    "active"
                } else {
                    "reduce"
                };
                let asked = json!({ "features": [{ "name": feature, "value": value }] });
                interface.call("Emulation.setEmulatedMedia", asked);
                scene.save(&format!("{theme}-{feature}"));
            }
            interface.eval(close);
            interface.eval("document.getElementById('site-button').click()");
            scene.save(&format!("{theme}-forced-site"));
            interface.eval(close);
            open_settings(&scene.browser, "Vie privée");
            scene.save(&format!("{theme}-forced-settings"));
        });
    }
}
