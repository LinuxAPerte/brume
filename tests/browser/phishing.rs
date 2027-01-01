//! Pages that pretend to be another one: the list has a page of a site where everyone puts theirs, and a whole site.

use std::{thread::sleep, time::Duration};

use serde_json::{Value, json};

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    https::untrusted,
    proxy::Proxy,
    server::{Answer::*, Site},
};

fn site() -> Site {
    Site::start(&[
        ("/fake", Page("<title>Bank</title>")),
        (
            "/good",
            Page("<title>Good</title><a id=link href=/fake>open</a>"),
        ),
        ("/away", Redirect("/fake")),
    ])
}

/// The buttons of the warning, from the first one.
const BUTTONS: &str = "[...document.querySelectorAll('.problem-actions button')].map((button) => button.textContent.trim())";

#[test]
fn a_fake_page_is_stopped_and_its_site_stays_open() {
    let site = site();
    let shared = |path: &str| site.url_of("shared.localhost", path);
    let profile = Profile::new("", json!({}));
    profile.set_fake_sites("||shared.localhost/fake^$all\nbank.localhost");
    // Only this interface has a page for the questions.
    let browser = profile.start_with(&["--web", &shared("/good")]);
    let page = browser.loaded(&shared("/good"));

    page.eval("document.querySelector('a').click()");
    let problem = json!({ "kind": "phishing", "address": shared("/fake") });
    assert_eq!(browser.problem(), problem);
    browser.send("navigate", json!({ "input": shared("/away") }));
    assert_eq!(browser.problem(), problem);
    browser.send(
        "navigate",
        json!({ "input": site.url_of("bank.localhost", "/good") }),
    );
    browser.until("S.page.problem?.kind === 'phishing' && S.page.url.includes('bank')");
    assert_eq!(site.count("/fake"), 0, "nothing was asked to the fake page");
    assert_eq!(site.count("/good"), 1);

    // To go back is the main answer, at the end of the line. To go on takes two gestures.
    assert_eq!(
        browser.get(BUTTONS),
        json!(["It is not a fake site", "Go back"])
    );
    browser.get("document.querySelectorAll('.problem-actions button')[0].click()");
    browser.until("document.querySelectorAll('.problem p').length === 3 - 1");
    assert_eq!(
        browser.get(BUTTONS),
        json!(["Take the risk and open it", "Go back"])
    );
    browser.send("open-blocked-page", json!({}));
    browser.loaded(&site.url_of("bank.localhost", "/good"));
    // The choice is for this one.
    browser.send("navigate", json!({ "input": shared("/fake") }));
    assert_eq!(browser.problem(), problem);
    browser.run("back");
    browser.until("!S.page.problem && S.page.painted && S.page.url.includes('bank')");
    browser.close();
}

/// The first start opens pages before the list is there, and a version without this list has the other ones already.
#[test]
fn a_list_that_comes_late_warns_about_the_open_page() {
    let site = site();
    let service = Site::start_secure(
        &[(
            "/domains/v2/domains_adblock.txt",
            Reply("200 OK", "! Title: test\nbank.localhost"),
        )],
        untrusted(),
    );
    let proxy = Proxy::start(&[
        ("hole.cert.pl", 443, service.address()),
        ("bank.localhost", site.address().port(), site.address()),
    ]);
    let profile = Profile::new("", proxy.settings());
    let fake = site.url_of("bank.localhost", "/good");
    let browser = profile.start();
    let page = browser.open(&fake);
    page.eval("window.written = 'a letter'");
    let ignore = json!({ "ignore": true });
    let extension = browser.blocker();
    extension.call("Security.setIgnoreCertificateErrors", ignore);
    browser.send("update-filters", json!({}));
    let warning = json!({ "kind": "phishing", "address": fake });
    assert_eq!(browser.problem(), warning);
    // Its scripts still run: they do not take it out of the warning.
    page.eval(&format!("location.href = '{}'", site.url("/fake")));
    sleep(Duration::from_millis(500));
    assert_eq!(browser.problem(), warning);
    browser.send("open-blocked-page", json!({}));
    // The page is the one of before, and not loaded again.
    let page = browser.loaded(&fake);
    assert_eq!(page.eval("window.written"), json!("a letter"));
    browser.close();
}

/// Whether the engine has a rule against this address.
fn is_stopped(browser: &Browser, address: &str) -> Value {
    browser.blocker().eval(&format!(
        "chrome.declarativeNetRequest.testMatchOutcome({{ url: '{address}', type: 'main_frame' }})
           .then(({{ matchedRules }}) => matchedRules.some((rule) => rule.ruleId === FAKES))"
    ))
}

/// The engine asks for a page without waiting for the decision of Brume: a rule stops the request too.
#[test]
fn nothing_is_asked_to_a_fake_site() {
    let bank = "http://bank.test/bank";
    let site = Site::start(&[
        (
            "/links",
            Page("<a id=link href=http://bank.test/bank>a</a><a id=away href=/away>b</a>"),
        ),
        ("/away", Redirect(bank)),
        ("/bank", Page("<title>Bank</title>")),
    ]);
    let names = ["shared.test", "bank.test", "www.bank.test"];
    let proxy = Proxy::start(&names.map(|name| (name, 80, site.address())));
    let mut settings = proxy.settings();
    settings["httpsOnly"] = json!(false);
    let profile = Profile::new("", settings);
    profile.set_fake_sites("bank.test\nwww.bank.test");
    let browser = profile.start();
    let links = "http://shared.test/links";
    let warning = json!({ "kind": "phishing", "address": bank });
    for _ in 0..5 {
        for way in ["link", "away"] {
            browser.open(links).click(&format!("#{way}"));
            assert_eq!(browser.problem(), warning);
        }
        browser.open(links);
        browser.send("navigate", json!({ "input": bank }));
        assert_eq!(browser.problem(), warning);
    }
    assert_eq!(site.count("/bank"), 0);
    let is_stopped = |address: &str| is_stopped(&browser, address);
    let below = "http://www.bank.test/bank";
    let stopped = [bank, below, links].map(is_stopped);
    assert_eq!(stopped, [json!(true), json!(true), json!(false)]);

    // Accepted, it opens and can be loaded again, though the site above it is named too.
    browser.send("navigate", json!({ "input": below }));
    browser.until("S.page.problem?.address.includes('www')");
    browser.send("open-blocked-page", json!({}));
    browser.loaded(below);
    assert_eq!([bank, below].map(is_stopped), [json!(true), json!(false)]);
    browser.run("reload");
    wait_until("the page is asked again", || site.count("/bank") == 2);
    browser.loaded(below);
    browser.send("navigate", json!({ "input": bank }));
    assert_eq!(browser.problem(), warning);
    assert_eq!(site.count("/bank"), 2);
    browser.close();
}

/// This list changes more often than the other ones.
#[test]
fn a_new_list_changes_the_rule_of_the_engine() {
    let site = Site::start(&[("/", Page("<title>Shop</title>"))]);
    let service = Site::start_secure(
        &[(
            "/domains/v2/domains_adblock.txt",
            Reply("200 OK", "! Title: test\nnew.test"),
        )],
        untrusted(),
    );
    let proxy = Proxy::start(&[
        ("hole.cert.pl", 443, service.address()),
        ("old.test", 80, site.address()),
        ("new.test", 80, site.address()),
    ]);
    let mut settings = proxy.settings();
    settings["httpsOnly"] = json!(false);
    let profile = Profile::new("", settings);
    profile.set_fake_sites("old.test");
    let browser = profile.start();
    let (old, new) = ("http://old.test/", "http://new.test/");
    let stopped = || [old, new].map(|address| is_stopped(&browser, address));
    wait_until("the first list is known", || {
        stopped() == [json!(true), json!(false)]
    });

    let ignore = json!({ "ignore": true });
    let extension = browser.blocker();
    extension.call("Security.setIgnoreCertificateErrors", ignore);
    browser.send("update-filters", json!({}));
    wait_until("the new list is known", || {
        stopped() == [json!(false), json!(true)]
    });
    browser.open(old);
    browser.send("navigate", json!({ "input": new }));
    let warning = json!({ "kind": "phishing", "address": new });
    assert_eq!(browser.problem(), warning);
    assert_eq!(site.count("/"), 1);
    browser.close();
}
