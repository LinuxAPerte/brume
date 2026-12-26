//! The demonstration that the installer opens: nothing goes out, and nothing of the user is read.

use std::{
    env, fs,
    net::UdpSocket,
    path::Path,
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
    try_everything(&browser, "https://cotesauvage.example/", &unreached, &call);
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
    browser.loaded("https://cotesauvage.example/");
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
                "Deux jours au bout du ponton",
                "124 logements pour ce week-end",
                "Le tour des dunes",
                "Départs de Lannivel",
                "Budget du festival",
            ])
    });
    browser.until("S.tabs.list.every((tab) => tab.icon)");
    assert_eq!(
        browser.get("S.tabs.groups.map((group) => group.name)"),
        json!(["Week-end", "Festival"])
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

/// `picture` is a file of Windows: the last line comes first, and blue before red.
fn save(picture: &[u8], path: &Path) {
    let number = |at: usize| u32::from_le_bytes(picture[at..at + 4].try_into().unwrap());
    let (width, height) = (number(18), number(22));
    let pixels = &picture[picture.len() - (width * height * 4) as usize..];
    let lines = pixels.chunks_exact(width as usize * 4).rev();
    let colours: Vec<u8> = lines
        .flat_map(|line| line.as_chunks().0)
        .flat_map(|&[blue, green, red, _]| [red, green, blue])
        .collect();
    let mut file = png::Encoder::new(fs::File::create(path).unwrap(), width, height);
    file.set_color(png::ColorType::Rgb);
    file.set_compression(png::Compression::High);
    file.write_header()
        .unwrap()
        .write_image_data(&colours)
        .unwrap();
}

#[test]
#[ignore = "only makes the pictures of the installer"]
fn the_pictures_of_the_installer() {
    let folder = env::var_os("BRUME_PICTURES").expect("the folder of the pictures");
    // The README also has them in English.
    let language = env::var("BRUME_LANGUAGE").unwrap_or("french".into());
    for style in ["simple", "pixel"] {
        for theme in ["light", "dark"] {
            let window =
                json!({ "x": 0, "y": 0, "width": 1600, "height": 1000, "maximized": false });
            let settings = json!({ "language": language, "theme": theme, "window": window });
            let profile = Profile::new("", settings);
            let browser = profile.start_with(&["--demo", "--style", style, "--scale", "1.25"]);
            browser.until("S.tabs.list.every((tab) => tab.icon && !tab.loading)");
            // The installer says itself what the picture is.
            browser.interface().eval(
                "document.querySelector('.demo-banner').remove(), window.dispatchEvent(new Event('resize'))",
            );
            // The end of what moves in the interface.
            thread::sleep(Duration::from_secs(2));
            let path = Path::new(&folder).join(format!("{style}-{theme}.png"));
            save(&browser.picture(), &path);
            browser.close();
        }
    }
}
