//! The settings of the simple style: a first page with cards, then one page for each subject.

use serde_json::{Value, json};

use crate::{
    harness::{Browser, devtools::Page, profile::Profile},
    import::{chrome, confirm, preview},
    proxy::Proxy,
    server::{Answer, Site},
};

const FILE: &str = "<title>File</title><a id=file href=/slow.bin download>file</a>";

fn simple(mut settings: Value) -> Value {
    settings["style"] = json!("simple");
    settings
}

/// The settings of a browser that starts, in each style. `BRUME_OPTIONS` can still choose one style for both.
pub fn in_each_style(settings: Value) -> [Value; 2] {
    ["cells", "simple"].map(|style| {
        let mut settings = settings.clone();
        settings["style"] = json!(style);
        settings
    })
}

pub fn is_simple(browser: &Browser) -> bool {
    browser.get("S.settings.style") == "simple"
}

/// Opens the settings where the choices of `card` are: on a page of their own in the simple style, on the only page in the
/// other one.
pub fn open_settings<'a>(browser: &'a Browser, card: &str) -> Page<'a> {
    if browser.get("S.page?.kind") != "settings" {
        browser.run("settings");
    }
    let interface = browser.interface();
    if is_simple(browser) {
        interface.until("document.querySelector('.settings-head')");
        interface.eval("document.querySelector('.settings-head h1 button')?.click()");
        press_card(&interface, card);
        interface.until("document.querySelector('.settings-head h1 button')");
    }
    interface
}

fn press_card(interface: &Page, name: &str) {
    interface.until("document.querySelector('.home-card')");
    interface.eval(&format!(
        "[...document.querySelectorAll('.home-card')].find((card) => card.innerText.includes('{name}')).click()"
    ));
}

#[test]
fn every_page_of_the_settings_opens_and_the_search_finds_them() {
    let profile = Profile::new("", simple(json!({ "language": "english" })));
    let browser = profile.start();
    browser.run("settings");
    let interface = browser.interface();
    interface.until("document.querySelectorAll('.home-card').length === 12");
    for index in 0..12 {
        interface.eval(&format!(
            "document.querySelectorAll('.home-card')[{index}].click()"
        ));
        interface.until("document.querySelector('.settings-head h1 button')");
        assert_eq!(
            interface.eval("document.querySelector('.settings-body').children.length > 1"),
            true
        );
        interface.click(".settings-head h1 button");
        interface.until("document.querySelector('.home-card')");
    }
    interface.eval(
        "{ const field = document.querySelector('.small-search input'); field.value = 'encrypt';
           field.dispatchEvent(new Event('input', { bubbles: true })); }",
    );
    interface.until("document.querySelector('.home-results')");
    press_card(&interface, "Require encryption");
    interface.until("document.querySelector('.is-privacy #https')");
    interface.click("#https");
    browser.until("S.settings.httpsOnly === false");

    // Coming back to the settings starts from the first page.
    browser.run("close-tab");
    browser.run("settings");
    interface.until("document.querySelector('.home-quick')");
    press_card(&interface, "Passwords");
    let login = json!({ "action": "keep", "site": "lamp.example", "username": "ann", "password": "tide-5093" });
    browser.send("vault", login);
    interface.until("document.querySelector('.login-card h2')?.innerText === 'lamp.example'");
    let card = interface.eval("document.querySelector('.settings-page').innerText");
    assert!(!card.as_str().unwrap().contains("tide-5093"));
    browser.close();
}

#[test]
fn a_refused_restart_changes_nothing_on_the_pages() {
    let site = Site::start(&[("/a", Answer::Page(FILE)), ("/slow.bin", Answer::SlowFile)]);
    let proxy = Proxy::start(&[]);
    let mut settings = simple(proxy.settings());
    settings["mullvad"] = json!(false);
    settings["language"] = json!("english");
    let profile = Profile::new("", settings);
    let browser = profile.start();
    browser.open(&site.url("/a")).click("#file");
    browser.until("S.downloads[0]?.state === 'running'");
    browser.run("settings");
    let interface = browser.interface();
    let refuse = || {
        browser.until("S.question");
        interface.click(".prompt .is-primary");
        browser.until("!S.question");
    };

    press_card(&interface, "Language and system");
    interface.until("document.querySelector('[name=language]')");
    let languages = "[...document.querySelectorAll('[name=language]')].map((one) => one.checked)";
    let before = interface.eval(languages);
    interface.eval(
        "[...document.querySelectorAll('[name=language]')].find((one) => !one.checked).click()",
    );
    refuse();
    assert_eq!(browser.get("S.settings.language"), "english");
    assert_eq!(interface.eval(languages), before);
    interface.click(".settings-head h1 button");

    press_card(&interface, "Mullvad");
    interface.until("document.querySelector('#mullvad-switch')");
    interface.eval("document.querySelector('#mullvad-switch').click()");
    refuse();
    assert_eq!(browser.get("S.settings.mullvad"), false);
    assert_eq!(
        interface.eval("document.querySelector('#mullvad-switch').checked"),
        false
    );
    // Nothing uses the port while the mode is off: nothing is asked.
    interface.eval("document.querySelector('[name=port]').value = 9; document.querySelector('.proxy-fields [type=submit]').click()");
    browser.until("S.settings.proxyPort === 9");
    assert!(browser.get("S.question").is_null());
    browser.close_anyway();
}

#[test]
fn the_import_has_its_page() {
    let site = Site::start(&[("/", Answer::Page("<title>Kept</title>"))]);
    let profile = Profile::new(
        "||ads-example.com^",
        simple(json!({ "language": "english" })),
    );
    chrome(&profile, &site.url("/"));
    let browser = profile.start();
    preview(&browser);
    browser.run("settings");
    let interface = browser.interface();
    press_card(&interface, "Import");
    interface.until("document.querySelectorAll('li input').length === 4");
    let ticked = "[...document.querySelectorAll('li input')].filter((box) => box.checked).map((box) => box.closest('label').textContent)";
    assert_eq!(
        interface.eval(ticked),
        json!(["boat-example.com", "127.0.0.1"])
    );
    confirm(&browser, &["127.0.0.1", "boat-example.com"]);
    browser.send("import", json!({ "step": "close" }));
    let erase = "[...document.querySelectorAll('button')].find((one) => one.innerText === 'Erase')";
    interface.until(erase);
    interface.eval(&format!("{erase}.click()"));
    browser.until("S.import.pages === 0");
    browser.close();
}

/// The page of the bars asks for less movement here, as `nothing_moves_when_windows_reduces_the_animations` does for the drawings
/// of the other style.
#[test]
fn nothing_moves_in_the_simple_style_when_windows_reduces_the_animations() {
    let site = Site::start(&[("/silence", Answer::Silence)]);
    let profile = Profile::new("", simple(json!({})));
    let browser = profile.start_with(&["--web"]);
    let interface = browser.interface();
    let running = "document.getAnimations().filter((animation) => animation.playState === 'running'
        && !(animation.timeline instanceof ScrollTimeline)).length";
    browser.send("navigate", json!({ "input": site.url("/silence") }));
    interface.until("document.querySelector('.is-loading, .loading')");
    // Something turns while the page loads.
    interface.until(&format!("{running} > 0"));
    let reduced = json!({ "features": [{ "name": "prefers-reduced-motion", "value": "reduce" }] });
    interface.call("Emulation.setEmulatedMedia", reduced);
    interface.until(&format!("{running} === 0"));
    browser.close();
}

/// The engine can make even a window that has no bar to scroll slide, as soon as something is under it.
#[test]
fn a_click_in_the_index_moves_the_page_and_not_the_window() {
    for settings in in_each_style(json!({})) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let interface = browser.interface();
        browser.run("settings");
        let (index, chosen) = if is_simple(&browser) {
            (".home-card", 2)
        } else {
            (".settings-index button", 3)
        };
        interface.until(&format!("document.querySelector('{index}')"));
        let is_whole = || {
            let sizes = interface.eval("[document.body.scrollHeight, innerHeight]");
            assert_eq!(sizes[0], sizes[1]);
        };
        is_whole();
        interface.eval(&format!(
            "document.querySelectorAll('{index}')[{chosen}].click()"
        ));
        if is_simple(&browser) {
            // The click opens a page at its top, so its last choice is what the page has to move for.
            interface.until("document.querySelector('.settings-page.is-privacy .option')");
            interface.eval(
                "[...document.querySelectorAll('.settings-page .option')].at(-1).scrollIntoView()",
            );
        }
        interface.until("document.querySelector('.settings-page').scrollTop > 0");
        is_whole();
        assert_eq!(interface.eval("document.body.scrollTop"), 0);
        browser.close();
    }
}
