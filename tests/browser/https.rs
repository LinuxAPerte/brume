use std::sync::Arc;

use rustls::{ServerConfig, crypto::ring, pki_types::PrivatePkcs8KeyDer};
use serde_json::{Value, json};

use crate::{
    harness::{profile::Profile, wait_until},
    proxy::Proxy,
    server::{Answer::*, Request, Site},
};

/// A certificate that nobody signed.
#[expect(
    deprecated,
    reason = "a local server does not need post-quantum algorithms"
)]
pub fn untrusted() -> Arc<ServerConfig> {
    let names = ["127.0.0.1", "cert.test"].map(str::to_owned);
    let made = rcgen::generate_simple_self_signed(names).unwrap();
    let key = PrivatePkcs8KeyDer::from(made.signing_key.serialize_der());
    let config = ServerConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![made.cert.der().clone()], key.into());
    Arc::new(config.unwrap())
}

/// Loads an image and a frame over HTTPS from the port in its address.
const PARTS: &str = "<title>Parts</title><body><script>
    const other = `https://${location.hostname}:${location.search.slice(1)}/a`;
    document.write(`<img src=\"${other}\"><iframe src=\"${other}\"></iframe>`);
    </script>";

#[test]
fn an_untrusted_certificate_is_always_refused() {
    let secure = Site::start_secure(&[("/a", Page("<title>A</title>"))], untrusted());
    let plain = Site::start(&[("/a", Page("<title>A</title>")), ("/parts", Page(PARTS))]);
    let address = secure.url("/a");
    let port = address.rsplit(':').next().unwrap().replace("/a", "");
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let refused = json!({ "kind": "load", "error": "certificate" });
    browser.send("navigate", json!({ "input": address }));
    assert_eq!(browser.problem(), refused);
    assert!(secure.connections() > 0);

    // The ways through other problems do not open this page.
    browser.send("accept-http", json!({ "remember": true }));
    assert_eq!(browser.problem(), refused);
    browser.send("open-blocked-page", json!({}));
    assert_eq!(browser.problem(), refused);
    let site = json!({ "site": "127.0.0.1", "list": "http", "included": true });
    browser.send("set-site", site);
    browser.set("httpsOnly", json!(false));
    let before = secure.connections();
    browser.run("reload");
    browser.until("S.page.problem && !S.page.loading");
    assert_eq!(browser.problem(), refused);
    assert!(secure.connections() > before);

    let page = browser.open(&plain.url("/a"));
    let script = format!("fetch('{address}').then(() => 'read', () => 'refused')");
    assert_eq!(page.eval(&script), "refused");
    assert_eq!(browser.get("S.page.problem"), json!(null));

    // Asked while the page is still loading.
    let before = secure.connections();
    let page = browser.open(&plain.url(&format!("/parts?{port}")));
    wait_until("the parts are asked", || secure.connections() > before + 1);
    page.until("document.title === 'Parts' && document.readyState === 'complete'");
    browser.until("!S.page.loading");
    assert_eq!(browser.get("S.page.problem"), json!(null));
    assert_eq!(secure.requests(), []);
    browser.close();
}

fn warning(address: &str) -> Value {
    json!({ "kind": "unencrypted", "address": address })
}

#[test]
fn an_unencrypted_page_needs_an_agreement() {
    let link = "<title>A</title><a id=link href=http://other.test/a>o</a>";
    let site = Site::start(&[("/a", Page(link)), ("/b", Page("<title>B</title>"))]);
    let secure = Site::start_secure(&[("/a", Page(""))], untrusted());
    let proxy = Proxy::start(&[
        ("shop.test", 80, site.address()),
        ("other.test", 80, site.address()),
        ("cert.test", 80, site.address()),
        ("cert.test", 443, secure.address()),
    ]);
    let profile = Profile::new("", proxy.settings());
    let browser = profile.start();

    // Nothing answers on the port of HTTPS.
    browser.send("navigate", json!({ "input": "http://shop.test/a" }));
    assert_eq!(browser.problem(), warning("http://shop.test/a"));
    assert!(proxy.was_asked("shop.test", 443));
    // The encrypted version has an untrusted certificate.
    browser.send("navigate", json!({ "input": "http://cert.test/a" }));
    assert_eq!(browser.problem(), warning("http://cert.test/a"));
    assert!(secure.connections() > 0);
    assert_eq!(secure.requests(), []);
    assert_eq!(site.requests(), []);

    browser.send("navigate", json!({ "input": "http://shop.test/a" }));
    assert_eq!(browser.problem(), warning("http://shop.test/a"));
    browser.send("accept-http", json!({ "remember": false }));
    browser.loaded("http://shop.test/a");
    assert_eq!(browser.get("S.page.connection"), "insecure");
    assert_eq!(browser.get("S.settings.httpSites"), json!([]));
    browser.open("http://shop.test/b");

    // The agreement is only for this site.
    browser.open("http://shop.test/a").click("#link");
    assert_eq!(browser.problem(), warning("http://other.test/a"));
    browser.run("back");
    browser.loaded("http://shop.test/a").click("#link");
    assert_eq!(browser.problem(), warning("http://other.test/a"));
    browser.send("accept-http", json!({ "remember": true }));
    browser.loaded("http://other.test/a");
    assert_eq!(browser.get("S.settings.httpSites"), json!(["other.test"]));
    browser.close();

    let browser = profile.start();
    browser.open("http://other.test/a");
    browser.send("navigate", json!({ "input": "http://shop.test/a" }));
    assert_eq!(browser.problem(), warning("http://shop.test/a"));
    browser.set("httpsOnly", json!(false));
    browser.close();

    let browser = profile.start();
    browser.open("http://shop.test/a");
    browser.close();
}

const LINKS: &str = "<title>L</title>
    <a id=link href=http://link.test/a>a</a>
    <a id=window target=_blank href=http://window.test/a>b</a>
    <a id=redirect href=/redirect>c</a>
    <button id=script onclick=\"location = 'http://script.test/a'\">d</button>";

#[test]
fn nothing_is_asked_without_encryption_before_the_agreement() {
    let site = Site::start(&[
        ("/links", Page(LINKS)),
        ("/redirect", Redirect("http://redirect.test/a")),
        ("/a", Page("<title>A</title>")),
    ]);
    let names = [
        "127.0.0.1",
        "typed.test",
        "tab.test",
        "link.test",
        "window.test",
        "redirect.test",
        "script.test",
        "name.test",
        "unblocked.test",
    ];
    let proxy = Proxy::start(&names.map(|name| (name, 80, site.address())));
    let mut settings = proxy.settings();
    settings["unblockedSites"] = json!(["unblocked.test"]);
    let profile = Profile::new("", settings);
    let browser = profile.start();
    let links = "http://127.0.0.1/links";
    let refused = |name: &str| {
        assert_eq!(browser.problem(), warning(&format!("http://{name}.test/a")));
    };

    // The engine is faster in a tab that already shows a page.
    browser.open(links);
    // The user name of this address looks like this machine.
    let disguised = "http://127.0.0.1:1@name.test/a";
    browser.send("navigate", json!({ "input": disguised }));
    // It is not kept either.
    assert_eq!(browser.problem(), warning("http://name.test/a"));
    browser.open(links);
    for name in ["typed", "unblocked"] {
        let address = format!("http://{name}.test/a");
        browser.send("navigate", json!({ "input": address }));
        refused(name);
    }
    for name in ["link", "redirect", "script"] {
        browser.open(links).click(&format!("#{name}"));
        refused(name);
    }
    browser.open(links).click("#window");
    browser.until("S.tabs.list.length === 2");
    refused("window");
    browser.send(
        "navigate",
        json!({ "input": "http://tab.test/a", "newTab": true }),
    );
    refused("tab");
    browser.close();

    // Connections are not counted: the engine opens some in advance, without sending anything.
    let is_local = |request: &Request| request.host == "127.0.0.1";
    assert!(
        site.requests().iter().all(is_local),
        "{:?}",
        site.requests()
    );
}

#[test]
fn this_machine_needs_no_encryption() {
    let site = Site::start(&[("/a", Page("<title>A</title>"))]);
    let names = ["127.0.0.1", "127.1.2.3", "::1", "localhost", "a.localhost"];
    let proxy = Proxy::start(&names.map(|name| (name, 80, site.address())));
    let profile = Profile::new("", proxy.settings());
    let browser = profile.start();
    for host in [
        "127.0.0.1",
        "127.1.2.3",
        "[::1]",
        "localhost",
        "a.localhost",
    ] {
        browser.open(&format!("http://{host}/a"));
        assert_eq!(browser.get("S.page.connection"), "local");
    }
    let named = "http://user:word@127.0.0.1/a";
    browser.send("navigate", json!({ "input": named }));
    browser.until("S.page.site === '127.0.0.1' && S.page.painted && !S.page.loading");
    assert_eq!(browser.get("S.page.problem"), json!(null));
    // This name only looks like an address of this machine.
    browser.send("navigate", json!({ "input": "http://127.0.0.1.test/a" }));
    assert_eq!(browser.problem(), warning("http://127.0.0.1.test/a"));
    browser.close();
}

#[test]
fn a_page_that_is_replaced_does_not_hide_the_warning() {
    let site = Site::start(&[("/a", Page("<title>A</title>"))]);
    let proxy = Proxy::start(&[("127.0.0.1", 80, site.address())]);
    let profile = Profile::new("", proxy.settings());
    let browser = profile.start();
    for number in 0..10 {
        let before = site.count("/a");
        browser.post("navigate", json!({ "input": "http://127.0.0.1/a" }));
        wait_until("the page is asked", || site.count("/a") > before);
        let address = format!("http://{number}.test/a");
        browser.send("navigate", json!({ "input": address }));
        assert_eq!(browser.problem(), warning(&address));
    }
    browser.close();
}
