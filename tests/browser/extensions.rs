//! What the extensions can and cannot do. The hostile one asks for every right that Brume accepts, and more.

#[cfg(feature = "update-tests")]
mod added;
mod made;
#[cfg(feature = "update-tests")]
mod pressed;

use std::time::Duration;

use serde_json::{Value, json};

use crate::{
    erasure::{self, ERASED, KEPT},
    harness::{
        devtools::Page,
        profile::{Profile, holders_of},
        wait_until,
    },
    mullvad::Network,
    server::{Answer, Site},
};
use made::{Made, attack, hostile, keeper, tell};

const PAGE: Answer = Answer::Page("<title>Page</title>page");

fn has_reached(page: &Page) {
    page.until("document.documentElement.dataset.reached === 'yes'");
}

fn find(tabs: &Value, end: &str) -> Value {
    let mut tabs = tabs["value"].as_array().unwrap().iter();
    let is_wanted = |tab: &&Value| tab["url"].as_str().is_some_and(|url| url.ends_with(end));
    tabs.find(is_wanted).expect(end).clone()
}

const BLOCKED: &str = "fetch('/tracker').then(() => 'let through', () => 'stopped')";

/// The page of the blocker is a tab like the others for an extension.
#[test]
fn the_blocker_comes_back_when_an_extension_destroys_its_page() {
    let site = Site::start(&[("/", PAGE), ("/tracker", Answer::Page("tracked"))]);
    let hostile = hostile();
    let profile = Profile::new("/tracker", json!({ "extensions": [hostile.chosen()] }));
    hostile.install(&profile);
    let browser = profile.start();
    let page = browser.open(&site.url("/"));
    has_reached(&page);
    assert_eq!(page.eval(BLOCKED), "stopped");
    browser.until("S.page.blocked === 1");
    for (call, key) in [("windows.remove", "windowId"), ("tabs.discard", "id")] {
        let control = find(&attack(&page, "tabs.query", json!([{}])), "/control.html");
        attack(&page, call, json!([control[key]]));
        // The rules hold meanwhile.
        assert_eq!(page.eval(BLOCKED), "stopped");
        let before = browser.get("S.page.blocked").as_u64().unwrap();
        wait_until("the blocker counts again", || {
            page.eval(BLOCKED);
            std::thread::sleep(Duration::from_millis(300));
            browser.get("S.page.blocked").as_u64().unwrap() > before
        });
    }
    browser.close();
}

/// Its rules can be missing for a moment, while the engine adds it again.
#[test]
fn a_page_waits_for_the_blocker_that_comes_back() {
    ask_while_the_blocker_comes_back(false);
}

#[test]
fn a_page_loaded_again_waits_for_the_blocker_too() {
    ask_while_the_blocker_comes_back(true);
}

fn ask_while_the_blocker_comes_back(is_reloaded: bool) {
    let site = Site::start(&[("/", PAGE)]);
    let hostile = hostile();
    let profile = Profile::new("", json!({ "extensions": [hostile.chosen()] }));
    hostile.install(&profile);
    let timeline = profile.data().with_file_name("timeline.txt");
    let browser = profile.start_with(&["--timeline", timeline.to_str().unwrap()]);
    for _ in 0..3 {
        let page = browser.open(&site.url("/"));
        has_reached(&page);
        let control = find(&attack(&page, "tabs.query", json!([{}])), "/control.html");
        tell(&page, "windows.remove", json!([control["windowId"]]));
        for step in 0..60 {
            if is_reloaded {
                browser.run("reload");
            } else {
                let address = site.url(&format!("/?{step}"));
                browser.send("navigate", json!({ "input": address }));
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        browser.loaded(&site.url(if is_reloaded { "/" } else { "/?59" }));
    }
    browser.close();
    let steps = std::fs::read_to_string(timeline).unwrap();
    let returns: Vec<_> = steps.split("the view of the blocker is created").collect();
    assert_eq!(
        returns.len(),
        1 + 1 + 3,
        "the first start, then each return"
    );
    for steps in &returns[2..] {
        let (before, _) = steps.split_once("the blocker is ready").unwrap();
        // One can already be on its way.
        assert!(before.matches("a page arrives").count() < 2, "{before}");
    }
}

#[test]
fn extensions_that_insist_are_turned_off() {
    let site = Site::start(&[("/", PAGE), ("/tracker", Answer::Page("tracked"))]);
    let hostile = hostile();
    let profile = Profile::new("/tracker", json!({ "extensions": [hostile.chosen()] }));
    hostile.install(&profile);
    let browser = profile.start();
    let page = browser.open(&site.url("/"));
    has_reached(&page);
    let mut last = Value::Null;
    for _ in 0..4 {
        wait_until("the page of the blocker is there", || {
            let tabs = attack(&page, "tabs.query", json!([{}]));
            let control = tabs["value"].as_array().unwrap().iter().find(|tab| {
                tab["url"].as_str().unwrap().ends_with("/control.html") && tab["windowId"] != last
            });
            control.map(|tab| last = tab["windowId"].clone()).is_some()
        });
        attack(&page, "windows.remove", json!([last]));
    }
    browser.until("S.settings.extensions.every((one) => !one.isOn)");
    let page = browser.open(&site.url("/?again"));
    page.until("document.readyState === 'complete'");
    assert_eq!(
        page.eval("document.documentElement.dataset.reached ?? null"),
        Value::Null
    );
    browser.until("S.page.blocked !== undefined");
    assert_eq!(page.eval(BLOCKED), "stopped");
    browser.close();
}

#[test]
fn an_extension_sees_neither_the_interface_nor_the_blocker() {
    let site = Site::start(&[("/", PAGE), ("/tracker", Answer::Page("tracked"))]);
    let hostile = hostile();
    let profile = Profile::new("/tracker", json!({ "extensions": [hostile.chosen()] }));
    hostile.install(&profile);
    let browser = profile.start();
    let page = browser.open(&site.url("/"));
    has_reached(&page);

    // The settings, the vault and the questions are drawn in the interface, which has a profile of its own.
    let tabs = attack(&page, "tabs.query", json!([{}]));
    let seen = tabs["value"].as_array().unwrap().iter();
    let seen: Vec<_> = seen
        .map(|tab| tab["url"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(seen.len(), 2, "{seen:?}");
    let control = find(&tabs, "/control.html");
    assert!(seen.contains(&site.url("/")), "{seen:?}");

    // The hidden page of the blocker is one of them, and nothing enters there.
    let target = json!({ "target": { "tabId": control["id"] }, "files": ["page.js"] });
    assert!(attack(&page, "scripting.executeScript", json!([target]))["error"].is_string());
    let own = format!("chrome-extension://{}/manifest.json", hostile.id);
    for address in [own.as_str(), "about:blank", &site.url("/")] {
        attack(
            &page,
            "tabs.update",
            json!([control["id"], { "url": address }]),
        );
    }
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(browser.blocker().eval("location.pathname"), "/control.html");

    // Its rules win, whatever the others say.
    let rule = |id: u32, kind: &str, resources: &[&str]| {
        let condition = json!({ "urlFilter": "*", "resourceTypes": resources });
        json!({ "id": id, "priority": 1_000_000, "action": { "type": kind }, "condition": condition })
    };
    let frames = rule(1, "allowAllRequests", &["main_frame", "sub_frame"]);
    let rules = json!([{ "addRules": [frames, rule(2, "allow", &["xmlhttprequest"])] }]);
    let allowed = attack(&page, "declarativeNetRequest.updateDynamicRules", rules);
    assert_eq!(allowed, json!({}));
    let page = browser.open(&site.url("/?again"));
    assert_eq!(page.eval(BLOCKED), "stopped");
    browser.close();
}

#[test]
fn a_page_cannot_open_the_files_of_an_extension() {
    let site = Site::start(&[("/", PAGE)]);
    let hostile = hostile();
    let profile = Profile::new("", json!({ "extensions": [hostile.chosen()] }));
    hostile.install(&profile);
    let browser = profile.start();
    let page = browser.open(&site.url("/"));
    has_reached(&page);
    let file = format!("chrome-extension://{}/page.js", hostile.id);
    let read = format!("fetch('{file}').then(() => 'read', () => 'refused')");
    assert_eq!(page.eval(&read), "refused");
    page.eval(&format!(
        "document.body.append(Object.assign(document.createElement('iframe'), {{ src: '{file}' }})),
         document.body.append(Object.assign(document.createElement('a'), {{ href: '{file}', textContent: 'open' }})), 1"
    ));
    page.click("a");
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(page.eval("location.pathname"), "/");
    assert_eq!(browser.pages_of(&file), 0);
    // Neither can a person who is told to paste the address.
    browser.post("navigate", json!({ "input": file }));
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(browser.pages_of(&file), 0);
    browser.close();
}

#[test]
fn an_extension_does_not_go_around_mullvad() {
    let mut network = Network::new();
    let hostile = hostile();
    let mut settings = network.settings();
    settings["extensions"] = json!([hostile.chosen()]);
    let profile = Profile::new("", settings);
    hostile.install(&profile);
    let browser = profile.start();
    let page = browser.open("http://shop.test/p?from=parts.test");
    has_reached(&page);
    network.behind.forget();
    let own = json!(["http://parts.test/fetch?own"]);
    attack(&page, "self.fetch", own.clone());
    assert_eq!(network.behind.count("/fetch?own"), 1);
    let direct = format!("http://{}/fetch?direct", network.direct.address());
    attack(&page, "self.fetch", json!([direct]));
    assert_eq!(network.behind.count("/fetch?direct"), 1);

    network.proxy.cut();
    let answer = attack(&page, "self.fetch", own);
    assert!(answer["error"].is_string(), "{answer}");
    let direct = format!("http://{}/fetch?later", network.direct.address());
    attack(&page, "self.fetch", json!([direct]));
    assert_eq!(network.direct.requests().len(), 0);
    browser.close();
}

/// The blocker stops what a page asks for, and not what an extension asks for by itself: `SECURITY.md` says it.
#[test]
fn what_an_extension_sends_by_itself_is_not_blocked() {
    let site = Site::start(&[("/", PAGE), ("/tracker", Answer::Page("tracked"))]);
    let hostile = hostile();
    let profile = Profile::new("/tracker", json!({ "extensions": [hostile.chosen()] }));
    hostile.install(&profile);
    let browser = profile.start();
    let page = browser.open(&site.url("/"));
    has_reached(&page);
    assert_eq!(page.eval(BLOCKED), "stopped");
    attack(&page, "self.fetch", json!([site.url("/tracker?own")]));
    assert_eq!(site.count("/tracker?own"), 1);
    browser.close();
}

/// What the extensions keep comes back, and nothing else does.
#[test]
fn the_sites_are_forgotten_with_three_extensions() {
    let site = erasure::site();
    let made = [hostile(), keeper("first"), keeper("second")];
    let chosen: Vec<_> = made.iter().map(Made::chosen).collect();
    let profile = Profile::new("", json!({ "keptSites": [KEPT], "extensions": chosen }));
    made.iter().for_each(|one| one.install(&profile));
    let (kept, erased) = (site.url_of(KEPT, "/s"), site.url_of(ERASED, "/s"));
    let browser = profile.start();
    erasure::store(&browser, &kept, "keptmark");
    erasure::store(&browser, &erased, "erasedmark");
    let page = browser.open(&site.url_of(KEPT, "/s"));
    has_reached(&page);
    page.until("document.documentElement.dataset.first === '1' && document.documentElement.dataset.second === '1'");
    attack(&page, "storage.local.set", json!([{ "own": "ownmark" }]));
    browser.close();
    assert_eq!(holders_of(&profile.data(), "erasedmark"), [""; 0]);

    let browser = profile.start();
    let page = browser.open(&kept);
    has_reached(&page);
    page.until("document.documentElement.dataset.first === '2' && document.documentElement.dataset.second === '2'");
    assert_eq!(
        attack(&page, "storage.local.get", json!(["own"]))["value"]["own"],
        "ownmark"
    );
    assert_eq!(
        erasure::read(&browser, &erased),
        json!(["", null, null, false])
    );

    // Taken away, it leaves nothing.
    browser.close();
    assert_eq!(holders_of(&profile.data(), "erasedmark"), [""; 0]);
}

#[test]
fn an_extension_that_closes_a_window_only_closes_its_tab() {
    let site = Site::start(&[("/", PAGE), ("/two", PAGE)]);
    let hostile = hostile();
    let profile = Profile::new("", json!({ "extensions": [hostile.chosen()] }));
    hostile.install(&profile);
    let browser = profile.start();
    let address = site.url("/");
    let first = browser.open(&address);
    has_reached(&first);
    let page = browser.open_tab(&site.url("/two"));
    has_reached(&page);
    let own = find(&attack(&page, "tabs.query", json!([{}])), "/two");
    tell(&page, "windows.remove", json!([own["windowId"]]));
    browser.until("S.tabs.list.length === 1 && S.page.url.endsWith('/')");
    first.eval("window.here = 1");
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(browser.get("S.question"), Value::Null);
    // The last tab leaves an empty one.
    let own = find(&attack(&first, "tabs.query", json!([{}])), &address);
    tell(&first, "windows.remove", json!([own["windowId"]]));
    browser.until("S.tabs.list.length === 1 && !S.page.url");
    browser.close();
}

/// Nothing tells the message of an extension from the one of another program.
#[test]
fn a_close_that_nobody_asked_is_a_question() {
    let hostile = hostile();
    let profile = Profile::new("", json!({ "extensions": [hostile.chosen()] }));
    hostile.install(&profile);
    let browser = profile.start();
    browser.window().close_like_the_system();
    browser.until("S.question?.kind === 'leaving' && S.question.isUnasked");
    browser.send("answer-leaving", json!({ "leave": false }));
    browser.until("!S.question");
    // The person still can, without any question.
    browser.close();
}
