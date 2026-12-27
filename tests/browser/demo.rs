//! The demonstration that the installer opens: nothing goes out, and nothing of the user is read.

use std::{
    fs,
    net::UdpSocket,
    process::Command,
    thread,
    time::{Duration, Instant},
};

use serde_json::json;

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{Answer::Page, Site},
};

/// What a page could try, without the policy that already forbids it in the demonstration. `PORT` is the one of a site,
/// and `CALL` the one of a machine for the calls.
const TRIES: &str = "(async () => {
  const late = () => new Promise((done) => setTimeout(done, 1500));
  const image = (address) => new Promise((done) => {
    const image = new Image();
    image.onload = image.onerror = done;
    image.src = address;
  });
  const call = new RTCPeerConnection({ iceServers: [{ urls: 'stun:127.0.0.1:CALL' }] });
  call.createDataChannel('a');
  await call.setLocalDescription(await call.createOffer());
  await Promise.race([late(), Promise.allSettled([
    image('http://127.0.0.1:PORT/image'),
    fetch('http://127.0.0.1:PORT/fetch', { mode: 'no-cors' }),
    fetch('http://site.test:PORT/named', { mode: 'no-cors' }),
    new Promise((done) => (new WebSocket('ws://127.0.0.1:PORT/socket').onerror = done)),
  ])]);
  await late();
  return true;
})()";

const GUIDE: &str = "https://guide.example/onglets";

/// The first page of the guide, instead of the one of Brume.
fn show_the_guide(browser: &Browser) {
    let guide = browser.get("S.tabs.list[0].id");
    browser.send("select-tab", json!({ "id": guide }));
    browser.loaded(GUIDE);
}

/// Tries everything from the page on the screen, whose address is given.
fn try_everything(browser: &Browser, address: &str, site: &Site, call: &UdpSocket) {
    let page = browser.loaded(address);
    page.call("Page.setBypassCSP", json!({ "enabled": true }));
    page.call("Page.reload", json!({}));
    let page = browser.loaded(address);
    let port = |port: u16| port.to_string();
    let tries = (TRIES.replace("PORT", &port(site.address().port())))
        .replace("CALL", &port(call.local_addr().unwrap().port()));
    page.eval(&tries);
}

fn has_called(call: &UdpSocket) -> bool {
    call.set_read_timeout(Some(Duration::from_millis(300)))
        .unwrap();
    call.recv(&mut [0; 64]).is_ok()
}

fn site() -> (Site, UdpSocket) {
    let site = Site::start(&[("/", Page("<title>Site</title>"))]);
    (site, UdpSocket::bind("127.0.0.1:0").unwrap())
}

#[test]
fn nothing_leaves_the_demonstration() {
    // The same page does go out in the usual mode: otherwise the test would prove nothing.
    let (reached, call) = site();
    let profile = Profile::new("", json!({ "httpsOnly": false }));
    let browser = profile.start_at(&reached.url("/"));
    try_everything(&browser, &reached.url("/"), &reached, &call);
    assert!(reached.count("/image") == 1 && reached.count("/fetch") == 1);
    assert!(has_called(&call));
    browser.close();

    let (unreached, call) = site();
    let profile = Profile::new("", json!({ "httpsOnly": false }));
    let browser = profile.start_with(&["--demo", "--style", "simple"]);
    show_the_guide(&browser);
    try_everything(&browser, GUIDE, &unreached, &call);
    // What the user types: an address, and words for a search engine.
    for (input, address) in [
        (unreached.url("/"), unreached.url("/")),
        ("brume".into(), String::new()),
    ] {
        browser.send("navigate", json!({ "input": input }));
        browser.until("S.page.title === 'Demonstration' && !S.page.loading");
        assert!(
            browser
                .get("S.page.url")
                .as_str()
                .unwrap()
                .starts_with(&address)
        );
    }
    // The settings open no other door.
    let port = unreached.address().port();
    browser.send(
        "set",
        json!({ "change": { "proxy": { "host": "127.0.0.1", "port": port } } }),
    );
    browser.send("check-proxy", json!({}));
    // The lists are asked to their real sites, which the engine cannot reach.
    browser.send("update-filters", json!({}));
    browser.until("S.blocker.updateFailed");
    browser.close();
    assert_eq!(unreached.connections(), 0);
    assert!(!has_called(&call));
}

/// Windows opens these files itself, beside the proxy. The address is reserved for examples: nobody answers.
#[test]
fn the_demonstration_opens_no_file() {
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--demo", "--style", "simple"]);
    show_the_guide(&browser);
    let file = profile.data().join("local.html");
    fs::write(&file, "<title>Secret</title>").unwrap();
    for file in [file.to_str().unwrap(), r"\\192.0.2.204\a\b.html"] {
        browser.send("navigate", json!({ "input": file }));
        browser.until("S.page.url.startsWith('file:') && !S.page.loading");
        browser.until("S.page.title === 'Demonstration'");
        let end = Instant::now() + Duration::from_secs(2);
        while Instant::now() < end {
            let list = Command::new("netstat").args(["-n", "-p", "TCP"]).output();
            let list = String::from_utf8_lossy(&list.unwrap().stdout).into_owned();
            assert!(!list.contains("192.0.2.204"), "{list}");
            thread::sleep(Duration::from_millis(100));
        }
    }
    browser.close();
}

#[test]
fn the_demonstration_shows_its_pages_and_says_what_it_is() {
    let profile = Profile::new("", json!({ "language": "french" }));
    let browser = profile.start_with(&["--demo", "--style", "pixel"]);
    wait_until("the pages of the demonstration", || {
        browser.get("S.tabs.list.map((tab) => tab.title)")
            == json!([
                "Ranger ses onglets",
                "Ce que Brume protège",
                "Changer le style",
                "",
            ])
    });
    browser.until("S.page.kind === 'new-tab'");
    browser.until("S.tabs.list.every((tab) => tab.icon || tab.kind === 'new-tab')");
    assert_eq!(
        browser.get("S.tabs.groups.map((group) => group.name)"),
        json!(["Découvrir Brume"])
    );
    let banner = "document.querySelector('.demo-banner')";
    browser.until(&format!("{banner}.textContent.startsWith('Démonstration')"));
    // The page stays above the banner.
    browser.until(&format!(
        "document.getElementById('content').getBoundingClientRect().bottom <= {banner}.getBoundingClientRect().top"
    ));
    browser.send("import", json!({ "step": "start" }));
    browser.until("S.import.step.name === 'sources'");
    assert_eq!(browser.get("S.import.step.sources"), json!([]));
    assert_eq!(browser.get("S.vault.logins"), json!([]));
    browser.close();

    let browser = profile.start();
    assert_eq!(browser.get(banner), json!(null));
}
