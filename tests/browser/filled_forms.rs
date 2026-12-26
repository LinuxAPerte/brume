//! Which fields receive a saved password: those of the ordinary sites, and none that nobody can see.

use serde_json::json;

use crate::{
    harness::{Browser, devtools::Page as View, profile::Profile},
    https::untrusted,
    server::{Answer::Page, Site},
    vault::{fill, open_secure, save_login},
};

const STYLE: &str = "<style>body { margin: 0; font: 16px sans-serif }
    input { width: 240px; height: 32px; display: block }</style>";
const FORM: &str = "<form action='/in' method='post'><input name='user'><input type='password' name='pass'></form>";

/// The word FORM is replaced by a form.
const ORDINARY: [(&str, &str); 11] = [
    ("/plain", "FORM"),
    ("/under-a-bar", "<div style='height: 1800px'>Text</div>FORM<div style='height: 900px'></div>
        <div style='position: fixed; inset: auto 0 0; height: 140px; background: #eee'>Cookies?</div>"),
    ("/under-a-header", "<div style='height: 1800px'>Text</div>FORM<div style='height: 2400px'></div>
        <div style='position: fixed; inset: 0 0 auto; height: 90px; background: #eee'>Menu</div>
        <script>scrollTo(0, 3000)</script>"),
    ("/icon", "<form action='/in'><input name='user'><div style='position: relative; width: 240px'>
        <input type='password' name='pass'><i style='position: absolute; right: 0; top: 0;
        width: 40px; height: 32px; background: #ccc'></i></div></form>"),
    ("/label", "<form action='/in'><div style='position: relative'><input id='u' name='user'>
        <label for='u' style='position: absolute; inset: 0'>Name</label></div>
        <div style='position: relative'><input id='p' type='password' name='pass'>
        <label for='p' style='position: absolute; inset: 0'>Password</label></div></form>"),
    ("/hint", "<form action='/in'><div style='position: relative; width: 240px'><input name='user'>
        <span style='position: absolute; inset: 0'>Name</span></div>
        <div style='position: relative; width: 240px'><input type='password' name='pass'>
        <span style='position: absolute; inset: 0'>Password</span></div></form>"),
    ("/box", "<div style='position: fixed; inset: 0; background: #0008'><div style='overflow: auto;
        height: 200px; width: 400px; margin: 40px; background: white'>
        <div style='height: 500px'>Text</div>FORM</div></div>"),
    ("/dialog", "<dialog>FORM</dialog><script>document.querySelector('dialog').showModal()</script>"),
    ("/wide", "<style>input { width: 2600px }</style>FORM"),
    ("/appearing", "<style>form { animation: show 300ms } @keyframes show { from { opacity: 0 } }</style>
        FORM"),
    // The fields hide the properties of their form.
    ("/names", "<form action='/in'><input name='user'><input type='password' name='pass'>
        <input name='parentElement'><input name='matches'><input name='closest'>
        <input name='getAttribute'></form>"),
];

/// Each one comes before an ordinary form, which must be the one that receives the password.
const UNSEEN: [(&str, &str); 9] = [
    ("/faded", "<form action='/in'><input type='password' class='trap' style='opacity: .01'></form>"),
    ("/faded-form", "<form action='/in' style='opacity: .1'><div style='opacity: .1'>
        <input type='password' class='trap'></div></form>"),
    ("/filter", "<form action='/in' style='filter: opacity(0)'>
        <input type='password' class='trap'></form>"),
    ("/mask", "<form action='/in' style='mask-image: linear-gradient(transparent, transparent)'>
        <input type='password' class='trap'></form>"),
    ("/blend", "<form action='/in' style='mix-blend-mode: darken'>
        <input type='password' class='trap' style='color: white; background: white; border: 0'></form>"),
    ("/line", "<form action='/in'><input type='password' class='trap' style='clip-path: inset(49% 0)'>
        </form>"),
    ("/slot", "<form action='/in' style='height: 2px; overflow: hidden'>
        <input type='password' class='trap' style='margin-top: -15px'></form>"),
    ("/narrow", "<form action='/in' style='transform: scale(.04, 1); transform-origin: left'>
        <input type='password' class='trap'></form>"),
    ("/picture", "<form action='/in' style='position: relative; width: 300px'>
        <input type='password' class='trap'><canvas
        style='position: absolute; inset: 0; width: 300px; height: 32px'></canvas></form>"),
];

const LATE: &str = "<title>Late</title><style>input { width: 240px; height: 32px }</style>
    <form action='/in'><input name='user' oninput='this.form.style.opacity = 0'>
    <input type='password' class='trap'></form>";

/// Fills each page, then gives it to `check`.
fn visit(pages: &[(&'static str, String)], check: impl Fn(&Browser, &View, &str)) {
    let answers: Vec<_> = pages
        .iter()
        .map(|(path, html)| (*path, Page(html.clone().leak())))
        .collect();
    let site = Site::start_secure(&answers, untrusted());
    let plain = Site::start(&[("/empty", Page("<title>Empty</title>"))]);
    let profile = Profile::new("", json!({}));
    save_login(&profile, &site);
    let browser = profile.start();
    for (path, _) in pages {
        let page = open_secure(&browser, &plain, &site.url(path));
        page.until("document.readyState === 'complete' && !document.getAnimations().length");
        check(&browser, &page, path);
    }
    browser.close();
}

fn is_filled(browser: &Browser, page: &View, path: &str) {
    println!("{path}");
    browser.send("vault", json!({ "action": "fill", "id": 7 }));
    page.until("document.querySelector('[name=pass]').value");
    assert_eq!(
        page.eval("document.querySelector('[name=user]').value"),
        "ann"
    );
}

#[test]
fn an_ordinary_form_is_filled() {
    let pages = ORDINARY.map(|(path, html)| {
        let html = html.replace("FORM", FORM);
        (path, format!("<title>{path}</title>{STYLE}{html}"))
    });
    visit(&pages, is_filled);
}

#[test]
fn a_field_that_nobody_sees_stays_empty() {
    let pages =
        UNSEEN.map(|(path, html)| (path, format!("<title>{path}</title>{STYLE}{html}{FORM}")));
    visit(&pages, |browser, page, path| {
        is_filled(browser, page, path);
        let trap = page.eval("document.querySelector('.trap').value");
        assert_eq!(trap, "", "{path}");
    });
}

#[test]
fn a_form_that_disappears_with_the_name_gets_no_password() {
    visit(&[("/late", LATE.to_owned())], |browser, page, _| {
        fill(browser, "fill-name-only");
        assert_eq!(page.eval("document.querySelector('.trap').value"), "");
    });
}
