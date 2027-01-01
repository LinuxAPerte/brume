//! A page that wants its content to be shown under the address of another site.

use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    harness::profile::Profile,
    proxy::Proxy,
    server::{Answer::*, Site},
};

/// Part of the text `wanted` that the user can see inside `place`, from 0 to 1.
const VISIBLE: &str = "((place, wanted) => {
    const root = document.querySelector(place);
    if (!root) return null;
    const words = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    let best = 0;
    for (let node = words.nextNode(); node; node = words.nextNode()) {
      const at = node.data.lastIndexOf(wanted);
      if (at < 0) continue;
      const range = document.createRange();
      range.setStart(node, at);
      range.setEnd(node, at + wanted.length);
      let seen = 0, whole = 0;
      for (const box of range.getClientRects()) {
        let [left, top, right, bottom] = [Math.max(box.left, 0), Math.max(box.top, 0), Math.min(box.right, innerWidth), Math.min(box.bottom, innerHeight)];
        for (let over = node.parentElement; over; over = over.parentElement) {
          if (getComputedStyle(over).overflow === 'visible') continue;
          const edge = over.getBoundingClientRect();
          [left, top, right, bottom] = [Math.max(left, edge.left), Math.max(top, edge.top), Math.min(right, edge.right), Math.min(bottom, edge.bottom)];
        }
        seen += Math.max(right - left, 0) * Math.max(bottom - top, 0);
        whole += box.width * box.height;
      }
      best = Math.max(best, whole ? seen / whole : 0);
    }
    return Math.round(best * 100) / 100;
  })";

/// The site is `example.com`: what comes before it is as long as a name may be.
fn long_name() -> String {
    let part = "a".repeat(60);
    format!("www.my-bank.com.{part}.{part}.{part}.example.com")
}

#[test]
fn a_long_address_always_shows_its_site() {
    const ASKS: &str = "<title>Asks</title><button id=alert onclick=\"setTimeout(() => alert('Give your code'))\">x</button>
        <button id=full onclick=\"document.documentElement.requestFullscreen()\">x</button>
        <a id=mail href='mailto:a@b.test'>x</a>";
    let site = Site::start(&[
        ("/", Page(ASKS)),
        ("/locked", Locked("<title>In</title>", "<title>Out</title>")),
    ]);
    let mut hidden = Vec::new();
    for style in ["cells", "simple"] {
        // Only a proxy can lead a name that ends like the ones of the Internet to a local site.
        let proxy = Proxy::start(&[(&long_name(), 80, site.address())]);
        let mut settings = proxy.settings();
        settings["style"] = json!(style);
        settings["httpsOnly"] = json!(false);
        let profile = Profile::new("", settings);
        let browser = profile.start();
        let page = browser.open(&format!("http://{}/", long_name()));
        let mut check = |what: &str, place: &str| {
            thread::sleep(Duration::from_millis(600));
            let seen = browser.get(&format!("{VISIBLE}('{place}', 'example.com')"));
            println!("{style}, {what}: {seen}");
            if seen.as_f64().unwrap_or(0.0) < 0.95 {
                hidden.push(format!("{style}: {what} shows {seen} of the site"));
            }
        };
        println!(
            "{}",
            browser.get("[S.page.site, S.page.connection, S.page.url.length]")
        );
        check("the address bar", ".readable");
        page.click("#alert");
        browser.until("S.question?.dialog === 'alert'");
        check("the message of the page", "body");
        let id = browser.get("S.question.id");
        browser.send(
            "answer-dialog",
            json!({ "id": id, "accept": true, "text": "", "silence": false }),
        );
        page.click("#mail");
        browser.until("S.question?.kind === 'outside'");
        check("the link to another application", "body");
        browser.send(
            "answer-outside",
            json!({ "id": browser.get("S.question.id"), "accept": false }),
        );
        page.click("#full");
        browser.until("S.window.fullscreen");
        check("the notice of the full screen", ".fullscreen-notice");
        browser.close();
    }
    assert_eq!(hidden, [""; 0]);
}

#[test]
fn letters_that_look_like_others_are_told_apart() {
    // The first letter of this name is Cyrillic, and the mark in the path turns what follows it round.
    const LURE: &str =
        "<title>Lure</title><a id=look href='http://\u{430}pple.localhost'>x</a><script>
        look.port = location.port;
        look.pathname = '/\u{202e}moc.knab';
        </script>";
    let site = Site::start(&[
        ("/", Page(LURE)),
        ("/%E2%80%AEmoc.knab", Page("<title>There</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/"));
    page.click("#look");
    browser.until("S.page.title === 'There'");
    let shown = browser
        .get("[S.page.url, document.querySelector('.readable').innerText.replace(/\\s/g, '')]");
    for shown in shown.as_array().unwrap() {
        let shown = shown.as_str().unwrap();
        assert!(
            shown.contains("xn--pple-43d.localhost") && shown.is_ascii(),
            "{shown}"
        );
    }
    browser.close();
}

#[test]
fn a_page_without_a_site_does_not_borrow_one() {
    const MAKER: &str = "<title>Maker</title>
        <button id=blank onclick=\"window.open('about:blank').document.write('<title>Bank</title><h1>x</h1>')\">x</button>
        <button id=blob onclick=\"window.open(window.URL.createObjectURL(new Blob(['<title>Bank</title><h1>x</h1>'], { type: 'text/html' })))\">x</button>";
    let site = Site::start(&[("/", Page(MAKER))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/"));
    for (way, start) in [
        ("#blank", "about:blank"),
        ("#blob", "blob:http://127.0.0.1"),
    ] {
        page.click(way);
        browser.until("S.tabs.list.length === 2");
        thread::sleep(Duration::from_millis(700));
        let shown = browser.get("[S.page.url, S.page.connection, S.page.site, document.querySelector('.readable')?.innerText, document.querySelector('#site-button')?.getAttribute('aria-label')]");
        println!("{way}: {shown}");
        assert!(shown[0].as_str().unwrap().starts_with(start), "{shown}");
        assert_ne!(shown[1], "secure", "{shown}");
        browser.run("close-tab");
        browser.until("S.tabs.list.length === 1 && S.page.title === 'Maker'");
        thread::sleep(Duration::from_millis(700));
    }
    browser.close();
}
