//! Settings that restart the engine while a file is being downloaded.

use serde_json::json;

use crate::{
    harness::{devtools::Page, profile::Profile},
    proxy::Proxy,
    server::{Answer, Site},
    settings_pages::{in_each_style, open_settings},
};

const LINK: &str = "<title>A</title><a id=file href=/slow.bin>x</a>";
/// The card of the simple style with the language.
const LANGUAGE: &str = "Language";
const LANGUAGES: &str =
    "[...document.querySelectorAll('[name=language]')].map((input) => input.checked)";
const FRENCH: &str = "[aria-labelledby=language-label] label:nth-child(2)";
/// What the interface shows of the Mullvad mode: the switch and the toolbar.
const SHOWS_MULLVAD: &str = "[document.querySelector('#mullvad-switch').checked,
    !document.querySelector('#mullvad-button').classList.contains('is-off')]";

fn scroll_to(interface: &Page, selector: &str) {
    interface.eval(&format!(
        "document.querySelector('{selector}').scrollIntoView({{ behavior: 'instant', block: 'center' }}); 0"
    ));
}

#[test]
fn a_refused_setting_does_not_change() {
    let site = Site::start(&[("/a", Answer::Page(LINK)), ("/slow.bin", Answer::SlowFile)]);
    let proxy = Proxy::start(&[]);
    let mut settings = proxy.settings();
    settings["mullvad"] = json!(false);
    // The simple style only shows this button, while the mode is off, to those who choose it.
    settings["barButtons"] = json!(["mullvad"]);
    for settings in in_each_style(settings) {
        let profile = Profile::new("", settings);
        let mut browser = profile.start();
        browser.open(&site.url("/a")).click("#file");
        browser.until("S.downloads[0]?.state === 'running'");
        let interface = open_settings(&browser, LANGUAGE);

        interface.click(FRENCH);
        browser.until("S.question");
        let question = json!({ "kind": "restarting", "count": 1, "mullvadStaysOff": false });
        assert_eq!(browser.get("S.question"), question);
        // The question comes back after the one about leaving.
        browser.post("window", json!({ "action": "close" }));
        browser.until("S.question.kind === 'leaving'");
        browser.send("answer-leaving", json!({ "leave": false }));
        browser.until("S.question?.kind === 'restarting'");
        interface.click(".prompt .is-primary");
        browser.until("!S.question");
        assert_eq!(browser.get("S.settings.language"), "english");
        assert_eq!(interface.eval(LANGUAGES), json!([false, false, true]));

        // The mode never looks on while it is not.
        open_settings(&browser, "Mullvad");
        scroll_to(&interface, "#mullvad-switch");
        interface.click("#mullvad-switch");
        browser.until("S.question?.mullvadStaysOff");
        assert_eq!(interface.eval(SHOWS_MULLVAD), json!([false, false]));
        interface.click(".prompt .is-primary");
        browser.until("!S.question");
        assert_eq!(interface.eval(SHOWS_MULLVAD), json!([false, false]));
        assert_eq!(browser.get("S.settings.mullvad"), false);
        assert_eq!(browser.get("S.downloads[0].state"), "running");

        open_settings(&browser, LANGUAGE);
        scroll_to(&interface, FRENCH);
        interface.click(FRENCH);
        browser.until("S.question");
        browser.post("answer-restarting", json!({ "accept": true }));
        browser.wait_for_new_engine();
        assert_eq!(browser.get("S.settings.language"), "french");
        assert_eq!(browser.get("S.downloads"), json!([]));
        assert_eq!(browser.get("S.question"), json!(null));
        browser.close();
    }
}

#[test]
fn nothing_is_asked_once_the_downloads_ended() {
    let site = Site::start(&[("/a", Answer::Page(LINK)), ("/slow.bin", Answer::SlowFile)]);
    let profile = Profile::new("", json!({}));
    let mut browser = profile.start();
    browser.open(&site.url("/a")).click("#file");
    browser.until("S.downloads[0]?.state === 'running'");
    browser.post("window", json!({ "action": "close" }));
    browser.until("S.question?.kind === 'leaving'");
    let id = browser.get("S.downloads[0].id");
    browser.send("download", json!({ "id": id, "action": "cancel" }));
    browser.until("!S.question");

    browser.post("set", json!({ "change": { "language": "french" } }));
    browser.wait_for_new_engine();
    assert_eq!(browser.get("S.settings.language"), "french");
    browser.close();
}

#[test]
fn a_setting_is_applied_once_nothing_is_interrupted() {
    let site = Site::start(&[("/a", Answer::Page(LINK)), ("/slow.bin", Answer::SlowFile)]);
    let proxy = Proxy::start(&[("shop.test", 80, site.address())]);
    let mut settings = proxy.settings();
    settings["httpsOnly"] = json!(false);
    for settings in in_each_style(settings) {
        let profile = Profile::new("", settings);
        let mut browser = profile.start();
        browser.open("http://shop.test/a").click("#file");
        browser.until("S.downloads[0]?.state === 'running'");
        let interface = open_settings(&browser, "Mullvad");

        // The field comes back to the port in use.
        let port = browser.get("S.settings.proxyPort");
        interface.eval("document.querySelector('[name=port]').value = 9; 0");
        scroll_to(&interface, ".proxy-fields");
        interface.click(".proxy-fields [type=submit]");
        browser.until("S.question?.kind === 'restarting'");
        interface.click(".prompt .is-primary");
        browser.until("!S.question");
        assert_eq!(browser.get("S.settings.proxyPort"), port);
        let field = interface.eval("Number(document.querySelector('[name=port]').value)");
        assert_eq!(field, port);

        scroll_to(&interface, "#mullvad-switch");
        interface.click("#mullvad-switch");
        browser.until("S.question?.kind === 'restarting'");
        assert_eq!(browser.get("S.settings.mullvad"), true);
        let id = browser.get("S.downloads[0].id");
        browser.post("download", json!({ "id": id, "action": "cancel" }));
        browser.wait_for_new_engine();
        assert_eq!(browser.get("S.settings.mullvad"), false);
        browser.close();
    }
}
