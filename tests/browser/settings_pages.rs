//! The settings: a first page with what nearly everybody looks for, then one page for each part.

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

/// Every page of the settings, by its name in `ui/settings.js`.
pub const PAGES: [&str; 11] = [
    "home",
    "look",
    "tabs",
    "privacy",
    "sites",
    "passwords",
    "downloads",
    "extensions",
    "moving",
    "advanced",
    "about",
];

/// Goes to one of `PAGES` like the user: by its card, or by the line that leads to it in the page of another one.
pub fn show(interface: &Page, page: &str) {
    interface.until("document.querySelector('.settings-head')");
    interface.eval("document.querySelector('.settings-head h1 button')?.click()");
    interface.until("document.querySelector('.settings-page.is-home .home-card')");
    let press = |selector: &str| {
        interface.until(&format!("document.querySelector('{selector}')"));
        interface.eval(&format!("document.querySelector('{selector}').click()"));
    };
    let part = match page {
        "home" => return,
        "sites" => "privacy",
        "moving" => "tabs",
        part => part,
    };
    press(&format!(".home-card[data-part={part}]"));
    if part != page {
        press(&format!("#way-{page}"));
    }
    interface.until(&format!(
        "document.querySelector('.settings-page.is-{page}')"
    ));
}

/// Opens the settings where the choices of `card` are: a name that is read there, or the one of a subject.
pub fn open_settings<'a>(browser: &'a Browser, card: &str) -> Page<'a> {
    if browser.get("S.page?.kind") != "settings" {
        browser.run("settings");
    }
    let interface = browser.interface();
    match card {
        "system" | "Language" => show(&interface, "home"),
        "Import" => show(&interface, "moving"),
        "Mullvad" => show(&interface, "advanced"),
        _ => {
            show(&interface, "home");
            press_card(&interface, card);
            interface.until("document.querySelector('.settings-page:not(.is-home)')");
        }
    }
    interface
}

/// Chooses in a list that opens, as the engine tells it after a click or a key.
pub fn pick(interface: &Page, list: &str, value: &str) {
    interface.until(&format!("document.querySelector('select#{list}')"));
    interface.eval(&format!(
        "{{ const list = document.querySelector('select#{list}'); list.value = '{value}'; list.dispatchEvent(new Event('change')); }}"
    ));
}

/// Puts what is far down in its page in the middle of the window, to press it.
pub fn reach(interface: &Page, selector: &str) {
    interface.until(&format!("document.querySelector('{selector}')"));
    interface.eval(&format!(
        "document.querySelector('{selector}').scrollIntoView({{ behavior: 'instant', block: 'center' }}); 0"
    ));
}

fn press_card(interface: &Page, name: &str) {
    interface.until("document.querySelector('.home-card')");
    interface.eval(&format!(
        "[...document.querySelectorAll('.home-card')].find((card) => card.innerText.includes('{name}')).click()"
    ));
}

#[test]
fn every_page_of_the_settings_opens_and_the_search_finds_them() {
    for settings in in_each_style(json!({ "language": "english" })) {
        let profile = Profile::new("", settings);
        let browser = profile.start();
        browser.run("settings");
        let interface = browser.interface();
        for page in PAGES {
            show(&interface, page);
            assert_eq!(
                interface.eval("document.querySelector('.settings-body').children.length > 1"),
                true
            );
            if page != "home" {
                interface.click(".settings-head h1 button");
                interface.until("document.querySelector('.settings-page.is-home .home-card')");
            }
        }
        // No card leads to a page that is not in the list.
        let cards = interface
            .eval("[...document.querySelectorAll('.home-card')].map((card) => card.dataset.part)");
        let known = |card: &Value| PAGES.contains(&card.as_str().unwrap());
        assert!(cards.as_array().unwrap().iter().all(known), "{cards}");
        interface.eval(
        "{ const field = document.querySelector('.small-search input'); field.value = 'encrypt';
           field.dispatchEvent(new Event('input', { bubbles: true })); }",
    );
        interface.until("document.querySelector('.home-results')");
        press_card(&interface, "Only open encrypted pages");
        interface.until("document.querySelector('.is-privacy #https')");
        // What was searched is in the middle, not lower than the window.
        interface.until(
            "(({ top, bottom }) => top > 100 && bottom < innerHeight - 100)(document.querySelector('#https').getBoundingClientRect())",
        );
        interface.click("#https");
        browser.until("S.settings.httpsOnly === false");

        // Coming back to the settings starts from the first page.
        browser.run("close-tab");
        browser.run("settings");
        interface.until("document.querySelector('.settings-page.is-home .home-card')");
        press_card(&interface, "Passwords");
        let login = json!({ "action": "keep", "site": "lamp.example", "username": "ann", "password": "tide-5093" });
        browser.send("vault", login);
        interface.until("document.querySelector('.login-card h2')?.innerText === 'lamp.example'");
        let card = interface.eval("document.querySelector('.settings-page').innerText");
        assert!(!card.as_str().unwrap().contains("tide-5093"));
        browser.close();
    }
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

    show(&interface, "home");
    interface.until("document.querySelector('[name=language]')");
    let languages = "[...document.querySelectorAll('[name=language]')].map((one) => one.checked)";
    let before = interface.eval(languages);
    interface.eval(
        "[...document.querySelectorAll('[name=language]')].find((one) => !one.checked).click()",
    );
    refuse();
    assert_eq!(browser.get("S.settings.language"), "english");
    assert_eq!(interface.eval(languages), before);

    show(&interface, "advanced");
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
    show(&interface, "moving");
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
        interface.until("document.querySelector('.home-card')");
        let is_whole = || {
            let sizes = interface.eval("[document.body.scrollHeight, innerHeight]");
            assert_eq!(sizes[0], sizes[1]);
        };
        is_whole();
        interface.eval("document.querySelector('.home-card[data-part=privacy]').click()");
        // The click opens a page at its top, so its last choice is what the page has to move for.
        interface.until("document.querySelector('.settings-page.is-privacy .option')");
        interface.eval(
            "[...document.querySelectorAll('.settings-page .option')].at(-1).scrollIntoView()",
        );
        interface.until("document.querySelector('.settings-page').scrollTop > 0");
        is_whole();
        assert_eq!(interface.eval("document.body.scrollTop"), 0);
        browser.close();
    }
}
