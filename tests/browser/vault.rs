//! Saved passwords in the pages. Windows Hello is never asked here: it would need somebody.

use serde_json::json;

use crate::{
    harness::{
        Browser,
        devtools::Page as View,
        profile::{Profile, holders_of},
        wait_until,
    },
    https::untrusted,
    platform::seal::seal,
    sealed,
    server::{Answer, Answer::Page, Site},
};

const PASSWORD: &str = "p\"4<ss>\\é-of-the-test";

const FORM: &str = "<title>Form</title><form action='/in' method='post'>
    <input type='search' name='q'><input name='nick' style='opacity: 0'>
    <input name='user'><input type='password' name='pass'>
    <input type='password' name='again' autocomplete='new-password'></form>
    <script>window.heard = [];
      addEventListener('input', (event) => heard.push(event.target.name))</script>";
const NAME: &str = "<title>Name</title><input type='email' name='user'>
    <input type='password' name='pass' style='display: none'>";
const NO_FORM: &str =
    "<title>None</title><input name='q'><input type='password' name='pass' hidden>";
const UNSAFE: &str = "<title>Unsafe</title><form action='http://127.0.0.1:1/in' method='post'>
    <input name='user'><input type='password' name='pass'></form>";
const UNSAFE_BUTTON: &str = "<title>Button</title><form action='/in' method='post' id='form'>
    <input name='user'><input type='password' name='pass'></form>
    <button form='form' formaction='http://127.0.0.1:1/in'>Sign in</button>";
/// Fields that nobody can see: cut, out of the page, under something else.
const UNSEEN: &str = "<title>Unseen</title><style>input { width: 200px; height: 30px }</style>
    <input type='password' style='clip-path: inset(100%)'>
    <input type='password' style='position: absolute; left: -9999px'>
    <div style='overflow: hidden; width: 0'><input type='password'></div>
    <div style='position: relative; width: 300px; height: 40px'><input type='password'>
      <p style='position: absolute; inset: 0; margin: 0; background: white'>Welcome</p></div>";
/// Below what the window shows, in a page that scrolls slowly, under a label that looks like its text.
const BELOW: &str = "<title>Below</title>
    <style>html { scroll-behavior: smooth } label { position: absolute; left: 0 }
      input { width: 200px; height: 30px }</style>
    <form action='/in' method='post' style='margin-top: 3000px; position: relative'>
    <label for='user' style='width: 200px; height: 30px'>Name</label><input id='user' name='user'>
    <input type='password' name='pass'></form>";
const EMPTY: &str = "<title>Empty</title>";

const VALUES: &str = "[...document.querySelectorAll('input')].map((field) => field.value)";

fn site() -> Site {
    let pages: [(&str, Answer); 8] = [
        ("/", Page(FORM)),
        ("/name", Page(NAME)),
        ("/no-form", Page(NO_FORM)),
        ("/unsafe", Page(UNSAFE)),
        ("/button", Page(UNSAFE_BUTTON)),
        ("/unseen", Page(UNSEEN)),
        ("/below", Page(BELOW)),
        ("/empty", Page(EMPTY)),
    ];
    Site::start_secure(&pages, untrusted())
}

/// Writes a vault that holds one login for this site, with the number 7.
pub fn save_login(profile: &Profile, site: &Site) {
    let origin = site.url("");
    let entry = json!({ "id": 7, "origin": origin, "username": "ann", "password": PASSWORD });
    let content = json!({ "last_id": 7, "entries": [entry] }).to_string();
    let sealed = seal(content.as_bytes(), "vault").unwrap();
    std::fs::write(profile.data().join("vault.bin"), sealed).unwrap();
}

/// Opens an address of a site whose certificate this tab accepts, and only this tab.
pub fn open_secure<'a>(browser: &'a Browser, plain: &Site, address: &str) -> View<'a> {
    let empty = plain.url("/empty");
    let page = browser.open_tab(&empty);
    // Another tab could be the one that accepts it.
    assert_eq!(browser.pages_of(&empty), 1, "two tabs have this address");
    page.call("Security.enable", json!({}));
    let ignore = json!({ "ignore": true });
    page.call("Security.setIgnoreCertificateErrors", ignore);
    browser.send("navigate", json!({ "input": address }));
    browser.loaded(address)
}

pub fn fill(browser: &Browser, message: &str) {
    browser.send("vault", json!({ "action": "fill", "id": 7 }));
    browser.until(&format!("V.toast?.code === '{message}'"));
}

#[test]
fn a_form_is_filled_after_a_click_and_never_sent() {
    let (site, plain) = (site(), Site::start(&[("/empty", Page(EMPTY))]));
    let profile = Profile::new("", json!({}));
    save_login(&profile, &site);
    let browser = profile.start();
    let page = open_secure(&browser, &plain, &site.url("/"));
    browser.until("document.getElementById('logins-button')");
    assert_eq!(page.eval(VALUES), json!(["", "", "", "", ""]));

    let interface = browser.interface();
    interface.click("#logins-button");
    interface.until("document.querySelector('.logins-panel .menu-item')");
    interface.allow(".logins-panel .menu-item");
    page.until("heard.length === 2");
    assert_eq!(page.eval(VALUES), json!(["", "", "ann", PASSWORD, ""]));
    assert_eq!(page.eval("heard"), json!(["user", "pass"]));
    assert_eq!(site.count("/in"), 0);

    // The interface knows the names, never the passwords.
    let state = browser.get("JSON.stringify(S)");
    assert!(state.as_str().unwrap().contains("ann"));
    assert!(!state.as_str().unwrap().contains("of-the-test"));
    let output = std::fs::read_to_string(profile.output()).unwrap();
    assert!(!output.contains("of-the-test"));
    browser.close();
    assert_eq!(holders_of(&profile.data(), "of-the-test"), [""; 0]);
}

/// The same with the panel that Brume draws itself.
#[test]
fn a_form_is_filled_from_the_drawn_panel() {
    let plain = [("/empty", Page(EMPTY)), ("/other", Page(EMPTY))];
    let (site, plain) = (site(), Site::start(&plain));
    let profile = Profile::new("", json!({}));
    save_login(&profile, &site);
    let browser = profile.start_with(&["--native"]);
    browser.open(&plain.url("/other"));
    assert!(!browser.has_part("Logins"), "an account of another site");
    let page = open_secure(&browser, &plain, &site.url("/"));
    wait_until("the button of the panel", || browser.has_part("Logins"));
    browser.click_on_part("Logins");
    wait_until("the panel", || browser.has_part("Account(7)"));
    assert_eq!(page.eval(VALUES), json!(["", "", "", "", ""]));
    browser.allow_part("Account(7)");
    page.until("heard.length === 2");
    assert_eq!(page.eval(VALUES), json!(["", "", "ann", PASSWORD, ""]));
    assert_eq!(site.count("/in"), 0);
    wait_until("the end of the panel", || {
        !browser.has_part("AccountsFrame")
    });
    assert!(!browser.has_page_of_the_interface());

    // What the bars know is in the output, since the test asked for it.
    let output = std::fs::read_to_string(profile.output()).unwrap();
    assert!(output.contains("ann") && !output.contains("of-the-test"));
    browser.close();
    assert_eq!(holders_of(&profile.data(), "of-the-test"), [""; 0]);
}

#[test]
fn the_other_forms_get_what_they_should() {
    let (site, plain) = (site(), Site::start(&[("/empty", Page(EMPTY))]));
    let profile = Profile::new("", json!({}));
    save_login(&profile, &site);
    let browser = profile.start();
    let page = open_secure(&browser, &plain, &site.url("/name"));
    fill(&browser, "fill-name-only");
    assert_eq!(page.eval(VALUES), json!(["ann", ""]));
    for (path, message) in [
        ("/no-form", "fill-no-form"),
        ("/unseen", "fill-no-form"),
        ("/unsafe", "fill-unsafe"),
        ("/button", "fill-unsafe"),
    ] {
        let address = site.url(path);
        browser.send("navigate", json!({ "input": address }));
        let page = browser.loaded(&address);
        fill(&browser, message);
        let written = page
            .eval("[...document.querySelectorAll('input')].filter((field) => field.value).length");
        assert_eq!(written, 0, "{path}");
    }
    let address = site.url("/below");
    browser.send("navigate", json!({ "input": address }));
    let page = browser.loaded(&address);
    browser.send("vault", json!({ "action": "fill", "id": 7 }));
    page.until("document.querySelector('[type=password]').value");
    assert_eq!(page.eval(VALUES), json!(["ann", PASSWORD]));
    browser.close();
}

#[test]
fn another_origin_never_gets_the_password() {
    let (saved, other) = (site(), site());
    let frame = format!(
        "<title>Frame</title><iframe src='{}'></iframe>",
        saved.url("/")
    );
    let plain = Site::start(&[
        ("/empty", Page(EMPTY)),
        ("/form", Page(FORM)),
        ("/frame", Page(frame.leak())),
    ]);
    let profile = Profile::new("", json!({}));
    save_login(&profile, &saved);
    let browser = profile.start();
    // Another port, another name for the same machine, no encryption, and the right page in a frame.
    let port = saved.address().port();
    let subdomain = format!("https://www.localhost:{port}/");
    let addresses = [
        other.url("/"),
        subdomain,
        plain.url("/form"),
        plain.url("/frame"),
    ];
    for address in addresses {
        let page = open_secure(&browser, &plain, &address);
        assert_eq!(
            browser.get("document.getElementById('logins-button')"),
            json!(null)
        );
        fill(&browser, "fill-other-site");
        let values = page.eval(VALUES);
        let is_empty = |value: &serde_json::Value| value == "";
        assert!(values.as_array().unwrap().iter().all(is_empty), "{address}");
        browser.send("close-tab", json!({ "id": browser.get("S.tabs.active") }));
    }
    let frames = saved.count("/");
    assert!(frames > 0, "the frame was never loaded");
    browser.close();
}

#[test]
fn a_page_that_leaves_during_the_click_gets_nothing() {
    let (saved, other) = (site(), site());
    let plain = Site::start(&[("/empty", Page(EMPTY))]);
    let profile = Profile::new("", json!({}));
    save_login(&profile, &saved);
    let browser = profile.start();
    for delay in [0, 1, 2, 4, 8, 16] {
        let page = open_secure(&browser, &plain, &saved.url("/"));
        let (from, to) = (saved.url("/"), other.url("/"));
        page.eval(&format!(
            "setTimeout(() => location.replace('{to}'), {delay}), true"
        ));
        browser.post("vault", json!({ "action": "fill", "id": 7 }));
        wait_until("the other site is there", || {
            page.try_eval("location.href + document.readyState")
                == Ok(json!(format!("{to}complete")))
        });
        let values = page.eval(VALUES);
        assert_eq!(
            values,
            json!(["", "", "", "", ""]),
            "{from} after {delay} ms"
        );
        browser.send("close-tab", json!({ "id": browser.get("S.tabs.active") }));
    }
    browser.close();
}

#[test]
fn a_page_that_crashes_leaves_no_password_on_the_disk() {
    let (site, plain) = (site(), Site::start(&[("/empty", Page(EMPTY))]));
    let profile = Profile::new("", json!({}));
    save_login(&profile, &site);
    let browser = profile.start();
    let page = open_secure(&browser, &plain, &site.url("/"));
    browser.send("vault", json!({ "action": "fill", "id": 7 }));
    page.until("heard.length === 2");
    page.crash();
    browser.until("S.page.problem?.kind === 'crashed'");
    // The report of the engine holds a part of the memory of the page.
    let reports = profile.data().join(r"engine\EBWebView\Crashpad\reports");
    wait_until("the report is deleted", || {
        std::fs::read_dir(&reports).unwrap().count() == 0
    });
    browser.kill();
    assert_eq!(holders_of(&profile.data(), "of-the-test"), [""; 0]);
}

#[test]
fn a_login_of_the_vault_is_sealed_too() {
    let other = Site::start_secure(&[], untrusted());
    let html = "<style>input { width: 240px; height: 32px; display: block }</style>
        <form action='/in'><input name=user><input type=password id=pass name=pass></form><script>
        pass.addEventListener('input', () => { post('/raw', pass.value); post('/ping', '1'); });</script>";
    let site = Site::start_secure(&[("/", Page(sealed::page(&other, html)))], untrusted());
    let plain = Site::start(&[("/empty", Page("<title>Empty</title>"))]);
    let profile = Profile::new("", json!({}));
    save_login(&profile, &site);
    let browser = profile.start();
    // A new tab each time, filled as soon as its page is there.
    for count in 1..=4 {
        other.forget();
        let view = open_secure(&browser, &plain, &site.url("/"));
        browser.send("vault", json!({ "action": "fill", "id": 7 }));
        view.until("pass.value");
        wait_until("the other requests leave", || other.count("/ping") > 0);
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert_eq!(sealed::received(&other), [""; 0], "tab {count}");
        browser.send("close-tab", json!({ "id": browser.get("S.tabs.active") }));
        browser.until("S.tabs.list.length === 1");
    }
    browser.close();
}
