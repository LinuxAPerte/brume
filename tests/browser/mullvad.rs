//! Mullvad mode with a local proxy. The proxy leads the local address of a page to another server:
//! a connection to the real one did not use the proxy.

use std::{
    fs,
    net::{Ipv4Addr, UdpSocket},
    process::Command,
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    proxy::Proxy,
    server::{Answer::*, Site},
};

/// Loads everything a page can load, from the host given in the address.
const PAGE: &str = "<title>P</title><body><script>
    const from = `//${new URLSearchParams(location.search).get('from')}`;
    new Image().src = `${from}/image`;
    fetch(`${from}/fetch`).catch(() => {});
    new WebSocket(`ws:${from}/socket`);
    const frame = document.createElement('iframe');
    frame.src = `${from}/frame`;
    document.body.append(frame);
    const worker = `fetch('http:${from}/worker').catch(() => {})`;
    new Worker(URL.createObjectURL(new Blob([worker])));
    </script>";

/// Gives what is typed to another site, and speaks to it for another reason.
const FORM: &str = "<title>F</title><input id=field type=email><script>
    const post = (path, body) =>
      fetch(`http://parts.test${path}`, { method: 'POST', mode: 'no-cors', body }).catch(() => {});
    field.oninput = () => { post('/typed', field.value); post('/fetch', 'hello'); };
    </script>";

const PARTS: &[&str] = &["/fetch", "/frame", "/image", "/socket", "/worker"];

pub struct Network {
    /// Must never see anything.
    pub direct: Site,
    /// Where the proxy leads.
    pub behind: Site,
    pub proxy: Proxy,
}

impl Network {
    pub fn new() -> Self {
        let answers = [
            ("/p", Page(PAGE)),
            ("/form", Page(FORM)),
            ("/image", Image),
            ("/fetch", Page("")),
            ("/frame", Page("")),
            ("/worker", Page("")),
        ];
        let (direct, behind) = (Site::start(&answers), Site::start(&answers));
        let proxy = Proxy::start(&[
            ("127.0.0.1", direct.address().port(), behind.address()),
            ("shop.test", 80, behind.address()),
            ("parts.test", 80, behind.address()),
        ]);
        Self {
            direct,
            behind,
            proxy,
        }
    }

    pub fn settings(&self) -> Value {
        let mut settings = self.proxy.settings();
        // No local server has a certificate that the engine trusts.
        settings["httpsOnly"] = json!(false);
        settings
    }

    /// Two pages: one with names, one with an address of this machine.
    fn pages(&self) -> [String; 2] {
        let local = format!("/p?from=127.0.0.1:{}", self.direct.address().port());
        [
            "http://shop.test/p?from=parts.test".into(),
            self.direct.url(&local),
        ]
    }

    /// Opens both pages and waits until everything arrived behind the proxy.
    fn open_pages(&self, browser: &Browser) {
        for (page, host) in self.pages().iter().zip(["parts.test", "127.0.0.1"]) {
            self.behind.forget();
            browser.open(page);
            wait_until("every part is asked", || {
                self.behind.asked(host, PARTS) == PARTS
            });
        }
    }

    /// Tries both pages and checks that nothing answers.
    fn fail_pages(&self, browser: &Browser) {
        for page in self.pages() {
            browser.send("navigate", json!({ "input": page }));
            assert_eq!(browser.problem()["kind"], "load");
        }
    }
}

#[test]
fn everything_goes_through_the_proxy_or_nowhere() {
    let mut network = Network::new();
    let profile = Profile::new("", network.settings());
    let browser = profile.start();
    network.open_pages(&browser);
    browser.until("S.proxy === 'connected'");
    assert!(network.proxy.was_asked("shop.test", 80));
    assert!(network.proxy.was_asked("parts.test", 80));
    // Names were never turned into addresses here, and the engine asks for nothing by itself.
    let hosts = ["127.0.0.1", "parts.test", "shop.test"].map(String::from);
    assert_eq!(network.proxy.hosts(), hosts.into());

    let page = browser.page(&network.pages()[1]);
    network.proxy.cut();
    network.behind.forget();
    let script = "fetch('/fetch').then(() => 'read', () => 'refused')";
    assert_eq!(page.eval(script), "refused");
    network.fail_pages(&browser);
    browser.send(
        "navigate",
        json!({ "input": network.pages()[0], "newTab": true }),
    );
    assert_eq!(browser.problem()["kind"], "load");
    browser.until("S.proxy === 'unreachable'");
    assert_eq!(network.behind.connections(), 0);

    network.proxy.restore();
    browser.send("check-proxy", json!({}));
    browser.until("S.proxy === 'connected'");
    browser.run("reload");
    browser.loaded(&network.pages()[0]);
    network.open_pages(&browser);
    assert_eq!(network.direct.connections(), 0);
    browser.close();
}

#[test]
fn what_is_held_back_never_goes_around_the_proxy() {
    let mut network = Network::new();
    let profile = Profile::new("", network.settings());
    let browser = profile.start();
    let page = browser.open("http://shop.test/form");
    page.click("#field");
    thread::sleep(Duration::from_millis(200));
    page.call("Input.insertText", json!({ "text": "ann@example.org" }));
    browser.until("S.page.sealed[0]?.kind === 'email'");
    wait_until("the other request leaves", || {
        network.behind.asked("parts.test", &["/fetch"]) == ["/fetch"]
    });
    assert_eq!(network.behind.count("/typed"), 0);

    network.proxy.cut();
    network.behind.forget();
    page.call("Input.insertText", json!({ "text": "x" }));
    page.eval("post('/fetch', 'again').then(() => 0)");
    assert_eq!(network.behind.connections(), 0);
    assert_eq!(network.direct.connections(), 0);
    browser.close_with_a_text();
}

#[test]
fn a_start_without_the_proxy_opens_nothing() {
    let mut network = Network::new();
    network.proxy.cut();
    let profile = Profile::new("", network.settings());
    let browser = profile.start_at(&network.pages()[1]);
    assert_eq!(browser.problem()["kind"], "load");
    network.fail_pages(&browser);
    browser.until("S.proxy === 'unreachable'");
    assert_eq!(network.direct.connections(), 0);

    network.proxy.restore();
    network.open_pages(&browser);
    assert_eq!(network.direct.connections(), 0);
    browser.close();
}

#[test]
fn the_mode_changes_while_pages_are_open() {
    let network = Network::new();
    let mut settings = network.settings();
    settings["mullvad"] = json!(false);
    let profile = Profile::new("", settings);
    let mut browser = profile.start();
    let page = &network.pages()[1];
    browser.open(page);
    wait_until("every part is asked", || {
        network.direct.asked("127.0.0.1", PARTS) == PARTS
    });
    assert_eq!(network.behind.connections(), 0);
    assert_eq!(browser.get("S.proxy"), "off");

    browser.post("set", json!({ "change": { "mullvad": true } }));
    browser.wait_for_new_engine();
    network.direct.forget();
    // The tab comes back by itself.
    browser.loaded(page);
    network.open_pages(&browser);
    browser.until("S.proxy === 'connected'");
    assert_eq!(network.direct.connections(), 0);
    browser.close();
}

/// Starts a call with two servers: one is asked for the public address, the other one is a relay.
fn prepare_call(browser: &Browser, address: &str, stun: &UdpSocket, relay: &Site) {
    let (stun, relay) = (stun.local_addr().unwrap(), relay.address());
    browser.open(address).eval(&format!(
        "(async () => {{
           const iceServers = [
             {{ urls: 'stun:{stun}' }},
             {{ urls: 'turn:{relay}?transport=tcp', username: 'a', credential: 'b' }},
           ];
           window.call = new RTCPeerConnection({{ iceServers }});
           window.found = [];
           call.onicecandidate = ({{ candidate }}) => {{
             if (candidate?.candidate) found.push(candidate.candidate);
           }};
           call.createDataChannel('x');
           await call.setLocalDescription(await call.createOffer());
         }})()"
    ));
}

#[test]
fn webrtc_gives_no_address() {
    let answers = [("/a", Page("<title>A</title>"))];
    let (direct, behind) = (Site::start(&answers), Site::start(&answers));
    let relay = Site::start(&[]);
    let address = direct.url("/a");
    let proxy = Proxy::start(&[("127.0.0.1", direct.address().port(), behind.address())]);
    let stun = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    stun.set_nonblocking(true).unwrap();
    let is_stun_asked = || stun.recv(&mut [0; 2000]).is_ok();

    // Without the mode, the same page finds an address and reaches both servers.
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    prepare_call(&browser, &address, &stun, &relay);
    browser.page(&address).until("found.length > 0");
    wait_until("the first server is asked", is_stun_asked);
    wait_until("the relay is asked", || relay.connections() > 0);
    browser.close();

    while is_stun_asked() {}
    direct.forget();
    relay.forget();
    let profile = Profile::new("", proxy.settings());
    let browser = profile.start();
    prepare_call(&browser, &address, &stun, &relay);
    let page = browser.page(&address);
    page.until("call.iceGatheringState === 'complete'");
    assert_eq!(page.eval("found"), json!([]));
    assert!(!is_stun_asked());
    assert_eq!(relay.connections() + direct.connections(), 0);
    browser.close();
}

/// Windows opens these folders itself. The addresses are reserved for examples: nobody answers.
#[test]
fn network_folders_are_refused() {
    const LOCAL: &str = "<title>L</title><p>Text</p><img src='file://192.0.2.201/a/b.png'>
        <iframe src='file://192.0.2.202/a/b.html'></iframe>";
    let proxy = Proxy::start(&[]);
    let profile = Profile::new("", proxy.settings());
    let browser = profile.start();
    let share = r"\\192.0.2.203\a\b.html";
    browser.send("navigate", json!({ "input": share }));
    let refused = json!({ "kind": "load", "error": "share" });
    assert_eq!(browser.problem(), refused);

    let file = profile.data().join("local.html");
    fs::write(&file, LOCAL).unwrap();
    browser.send("navigate", json!({ "input": file }));
    browser.until("S.page.title === 'L'");
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end {
        let list = Command::new("netstat").args(["-n", "-p", "TCP"]).output();
        let list = String::from_utf8_lossy(&list.unwrap().stdout).into_owned();
        let found: Vec<_> = list.lines().filter(|l| l.contains("192.0.2.20")).collect();
        assert!(found.is_empty(), "{found:?}");
        thread::sleep(Duration::from_millis(100));
    }
    browser.close();
}
