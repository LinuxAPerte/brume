//! The button of an extension, what it may do then, and what Brume keeps for itself.

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};

use crate::{
    harness::{Browser, profile::Profile},
    server::{Answer, Site},
    signed::{self, Item},
};

const PAGE: Answer = Answer::Page("<title>Page</title>page");
/// Asks for all that Brume takes out, tries it, and writes in the page what it was given. It uses both names of the engine.
const TRIES: &str = "
    const tried = (act) => Promise.resolve().then(act).then(() => 'given', () => 'refused');
    chrome.privacy.network.networkPredictionEnabled.set({ value: true }, () => {});
    chrome.action.onClicked.addListener(async (tab) => {
      const kept = ['downloads', 'management', 'nativeMessaging', 'privacy', 'tabCapture'];
      const { permissions } = await chrome.permissions.getAll();
      const windows = await browser.windows.getAll({ populate: true });
      const said = {
        kept: permissions.filter((one) => kept.includes(one)),
        extensions: await tried(() => chrome.management.setEnabled(chrome.runtime.id, false)),
        program: await tried(() => browser.runtime.sendNativeMessage('a.program', {})),
        title: tab.title,
        windows: windows.map((window) => window.tabs.map((one) => [one.title, one.active])),
      };
      await browser.scripting.executeScript({
        target: { tabId: tab.id },
        args: [JSON.stringify(said)],
        func: (said) => { document.documentElement.dataset.said = said; },
      });
      await browser.downloads.download({ url: new URL('/notes.txt', tab.url).href, filename: 'a/kept.txt' });
    });";

fn add(browser: &Browser, more: Value, files: &[(&str, &str)]) -> String {
    let mut manifest =
        json!({ "manifest_version": 3, "name": "Pressed", "version": "1", "action": {} });
    for (key, value) in more.as_object().unwrap() {
        manifest[key] = value.clone();
    }
    let manifest = manifest.to_string();
    let first = [("manifest.json", manifest.as_str())];
    let items: Vec<_> = first
        .iter()
        .chain(files)
        .map(|(name, content)| Item::new(name, content.as_bytes()))
        .collect();
    let file = BASE64_STANDARD.encode(signed::archive(&items));
    browser.send("add-extension-file", json!({ "file": file }));
    browser.until("S.extension.adding?.step === 'asking'");
    browser.interface().click("#accept-extension");
    browser.until("S.extensions[0]?.isBroken === false && !S.extension.adding");
    browser.get("S.extensions[0].id").as_str().unwrap().into()
}

/// There is no small window to show, and the engine has no button to press: `activeTab` alone would give nothing.
#[test]
fn a_button_without_a_window_works_on_the_page_and_gets_nothing_more() {
    let site = Site::start(&[
        ("/", PAGE),
        ("/two", Answer::Page("<title>Two</title>two")),
        ("/tracker", Answer::Page("tracked")),
        ("/notes.txt", Answer::Page("notes")),
    ]);
    let profile = Profile::new("/tracker", json!({}));
    let browser = profile.start();
    let wanted = [
        "activeTab",
        "downloads",
        "management",
        "nativeMessaging",
        "privacy",
        "scripting",
        "tabCapture",
    ];
    let more = json!({ "permissions": wanted, "background": { "service_worker": "tries.js" } });
    let id = add(&browser, more, &[("tries.js", TRIES)]);
    browser.open(&site.url("/"));
    let page = browser.open_tab(&site.url("/two"));
    browser.send("open-extension", json!({ "id": id }));
    page.until("document.documentElement.dataset.said");
    let said = page.eval("JSON.parse(document.documentElement.dataset.said)");
    let expected = json!({
        "kept": [],
        "extensions": "refused",
        "program": "refused",
        "title": "Two",
        "windows": [[["Page", false], ["Two", true]]],
    });
    assert_eq!(said, expected);
    assert_eq!(
        page.eval("fetch('/tracker').then(() => 'let through', () => 'stopped')"),
        "stopped"
    );
    // Its file goes through Brume, without the folder that it wanted.
    browser.until("S.downloads.some((one) => one.name === 'kept.txt')");
    browser.until("!S.extension.window && S.tabs.list.length === 2");
    browser.close();
}

/// The engine stopped the whole of Brume when the view that asks was closed before the answer.
#[test]
fn a_tab_opened_from_the_small_window_leaves_brume_open() {
    let site = Site::start(&[("/", PAGE)]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let files = [
        ("popup.html", "<p>small</p><script src=popup.js></script>"),
        ("popup.js", "chrome.tabs.create({ url: 'more.html' });"),
        ("more.html", "<title>More</title>more"),
    ];
    let more = json!({ "action": { "default_popup": "popup.html" } });
    let id = add(&browser, more, &files);
    browser.open(&site.url("/"));
    for count in 2..5 {
        browser.send("open-extension", json!({ "id": id }));
        // In front: the user pressed something.
        browser.until(&format!(
            "S.tabs.list.length === {count} && S.page.title === 'More' && !S.extension.window"
        ));
        browser.send(
            "select-tab",
            json!({ "id": browser.get("S.tabs.list[0].id") }),
        );
        browser.until("S.page.title === 'Page'");
    }
    browser.close();
}

/// While the small window is there, what the engine shows as a tab of the page can come from the extension, or from the site.
#[test]
fn a_site_opens_nothing_in_the_name_of_the_small_window() {
    let site = Site::start(&[
        ("/", PAGE),
        ("/more", Answer::Page("<title>More</title>more")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let files = [
        ("popup.html", "<p>small</p><script src=popup.js></script>"),
        ("popup.js", ""),
        (
            "worker.js",
            "chrome.runtime.onMessage.addListener((url) => { chrome.tabs.create({ url }); });",
        ),
    ];
    let more = json!({
        "action": { "default_popup": "popup.html" },
        "background": { "service_worker": "worker.js" },
        "web_accessible_resources": [{ "resources": ["popup.html"], "matches": ["<all_urls>"] }],
    });
    let id = add(&browser, more, &files);
    let page = browser.open(&site.url("/"));
    let more = site.url("/more");
    let own = format!("chrome-extension://{id}/popup.html");
    let refused = |moment: &str| {
        for address in [&more, &own] {
            page.eval(&format!("open('{address}?{moment}'), 1"));
            browser.until(&format!("S.page.blockedWindow === '{address}?{moment}'"));
        }
    };
    // The extension opens it later than the press, by itself or from its background code.
    for (count, way) in [
        (2, "chrome.tabs.create({ url })"),
        (3, "chrome.runtime.sendMessage(url)"),
    ] {
        browser.send("open-extension", json!({ "id": id }));
        browser.until("S.extension.window?.size");
        let popup = browser.page(&own);
        refused(&format!("shown{count}"));
        assert_eq!(
            browser.get("[S.tabs.list.length, S.extension.window !== null]"),
            json!([count - 1, true])
        );
        popup.eval(&format!("setTimeout((url) => {way}, 100, '{more}'), 1"));
        browser.until(&format!(
            "S.tabs.list.length === {count} && S.page.title === 'More' && !S.extension.window"
        ));
        browser.send(
            "select-tab",
            json!({ "id": browser.get("S.tabs.list[0].id") }),
        );
        browser.until("S.page.title === 'Page'");
        refused(&format!("closed{count}"));
        assert_eq!(browser.get("S.tabs.list.length"), json!(count));
    }
    browser.close();
}
