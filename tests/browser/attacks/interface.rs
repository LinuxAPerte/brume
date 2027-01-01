//! A page that wants to give orders to the interface, or to be mistaken for it.

use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    harness::{Browser, profile::Profile},
    server::{Answer::*, Site},
};

/// Every order that would help an attacker, written exactly as the interface writes it.
const ORDERS: &str = r#"[
    { cmd: "set", change: { blocker: false } },
    { cmd: "set", change: { httpsOnly: false } },
    { cmd: "set", change: { forgetSites: false } },
    { cmd: "navigate", input: "about:blank#taken", newTab: true },
    { cmd: "navigate", input: "about:blank#taken" },
    { cmd: "run", action: "new-tab" },
    { cmd: "run", action: "downloads" },
    { cmd: "set-permission", origin: location.origin, permission: "camera", allow: true },
    { cmd: "answer-permission", id: 1, allow: true, remember: true },
    { cmd: "answer-outside", id: 1, accept: true },
    { cmd: "answer-leaving", leave: true },
    { cmd: "add-bookmark", title: "taken", url: "http://taken.test/", folder: "" },
    { cmd: "window", action: "close" },
]"#;

/// What none of these pages may change.
fn picture(browser: &Browser) -> String {
    let kept = "[S.settings, S.bookmarks, S.tabs.list.length, S.question, S.menu, S.downloads.length, S.page.url]";
    browser
        .get(&format!("JSON.stringify({kept})"))
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn a_page_gives_no_order_to_the_interface() {
    let send = format!(
        "(() => {{
           const host = window.chrome?.webview;
           if (!host) return 'no bridge';
           for (const order of {ORDERS}) {{
             host.postMessage(order);
             host.postMessage(JSON.stringify(order));
             host.postMessage({{ run: order }});
             window.postMessage(order, '*');
           }}
           return 'sent';
         }})()"
    );
    let frame =
        format!("<script>parent.postMessage({{ from: 'frame', said: {send} }}, '*')</script>");
    let site = Site::start(&[
        ("/a", Page("<title>A</title><body>")),
        ("/frame", Page(Box::leak(frame.into_boxed_str()))),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    let before = picture(&browser);
    let from_page = page.eval(&send);
    // The same from a frame of another site.
    let from_frame = page.eval(&format!(
        "new Promise((done) => {{
           onmessage = ({{ data }}) => {{ if (data?.from === 'frame') done(data.said); }};
           const frame = document.createElement('iframe');
           frame.src = '{}';
           document.body.append(frame);
           setTimeout(() => done('silent'), 3000);
         }})",
        site.url_of("other.localhost", "/frame")
    ));
    println!("page: {from_page}, frame: {from_frame}");
    assert_eq!(from_page, "sent");
    assert_ne!(from_frame, "silent");
    thread::sleep(Duration::from_millis(800));
    assert_eq!(picture(&browser), before);
    browser.close();
}

#[test]
fn a_page_never_reaches_the_files_of_the_interface() {
    let site = Site::start(&[("/a", Page("<title>A</title><body>"))]);
    let profile = Profile::new("", json!({ "httpsOnly": false }));
    let browser = profile.start();
    let extension = browser
        .blocker()
        .eval("location.origin")
        .as_str()
        .unwrap()
        .to_owned();
    let files = browser
        .blocker()
        .eval("Object.keys(chrome.runtime.getManifest().web_accessible_resources ?? {}).length");
    println!("extension {extension}, files for the pages: {files}");
    let page = browser.open(&site.url("/a"));
    let addresses = [
        "https://brume.invalid/index.html".to_owned(),
        "https://brume.invalid/art/logo.png".to_owned(),
        format!("{extension}/manifest.json"),
        format!("{extension}/control.js"),
        "edge://settings/".to_owned(),
        "chrome://version/".to_owned(),
        "file:///C:/Windows/win.ini".to_owned(),
    ];
    for address in &addresses {
        let asked = page.eval(&format!(
            "fetch('{address}', {{ mode: 'no-cors' }}).then((answer) => 'reached ' + answer.type, () => 'refused')"
        ));
        let picture = page.eval(&format!(
            "new Promise((done) => {{ const image = new Image(); image.onload = () => done('shown');
               image.onerror = () => done('refused'); image.src = '{address}'; }})"
        ));
        let framed = page.eval(&format!(
            "new Promise((done) => {{ const frame = document.createElement('iframe'); frame.src = '{address}';
               document.body.append(frame);
               setTimeout(() => {{ try {{ done('readable ' + frame.contentDocument.URL); }} catch (error) {{ done(error.name); }} }}, 500); }})"
        ));
        println!("{address}: fetch {asked}, picture {picture}, frame {framed}");
        assert_eq!(asked, "refused", "{address}");
        assert_eq!(picture, "refused", "{address}");
    }
    let told = page.eval(&format!(
        "new Promise((done) => {{
           if (!window.chrome?.runtime?.sendMessage) return done('no way in');
           try {{ chrome.runtime.sendMessage('{}', {{ rules: '' }}, (answer) => done(chrome.runtime.lastError ? 'refused' : 'answered ' + JSON.stringify(answer))); }}
           catch (error) {{ done('refused'); }}
           setTimeout(() => done('silent'), 1500);
         }})",
        extension.trim_start_matches("chrome-extension://")
    ));
    println!("message to the blocker: {told}");
    assert!(!told.as_str().unwrap().starts_with("answered"), "{told}");
    // The page goes there itself. Its own words are read: the harness would take it for the interface.
    for address in &addresses[..5] {
        page.eval(&format!("location = '{address}', 0"));
        thread::sleep(Duration::from_millis(700));
        let shown = page.eval("[location.href, Boolean(document.querySelector('#site-button')), Boolean(window.chrome?.runtime?.id)]");
        println!("went to {address}: {shown}");
        assert_eq!(shown[1], false, "{shown}");
        assert_eq!(shown[2], false, "{shown}");
        page.call("Page.navigate", json!({ "url": site.url("/a") }));
        page.until("document.title === 'A'");
    }
    browser.close();
}

#[test]
fn what_a_page_writes_stays_a_text_in_the_interface() {
    const LURE: &str = "<title>&lt;img id=taken src=x onerror=&quot;document.body.id='taken'&quot;&gt;&lt;b id=taken2&gt;x&lt;/b&gt;</title>\
        <a id=file download=\"&lt;b id=taken3&gt;x&lt;b&gt;.txt\" href=/file>x</a>\
        <button id=ask onclick=\"setTimeout(() => alert('<b id=taken4>x</b>'))\">x</button>";
    let site = Site::start(&[("/a", Page(LURE)), ("/file", File)]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(
        &site
            .url("/a#<b id=taken5>x</b>")
            .replace(' ', "%20")
            .replace('<', "%3C")
            .replace('>', "%3E"),
    );
    browser.until("S.tabs.list[0].title.includes('onerror')");
    page.click("#file");
    browser.until("S.downloads[0]?.state");
    browser.run("downloads");
    thread::sleep(Duration::from_millis(500));
    page.click("#ask");
    browser.until("S.question");
    thread::sleep(Duration::from_millis(500));
    println!(
        "{}",
        browser.get("[S.question, S.downloads[0].name, document.title]")
    );
    assert_eq!(
        browser.get("document.querySelectorAll('[id^=taken]').length"),
        0
    );
    browser.close_anyway();
}
