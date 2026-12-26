//! Files analysed by VirusTotal, whose place is taken by a server of this machine. The Mullvad mode makes
//! sure of it: every request goes to a proxy that does not lead to the real one.

use std::fs;

use serde_json::{Value, json};

use crate::{
    harness::{
        Browser,
        profile::{Profile, holders_of},
        wait_until,
    },
    https::untrusted,
    platform::{hash::sha256, seal::seal},
    proxy::Proxy,
    server::{
        Answer::{self, Page, Program, Redirect, Reply, Silence},
        Request, Site,
    },
};

const KEY: &str = "0123456789abcdefOfTheTest";
const HOST: &str = "www.virustotal.com";
/// Fingerprint of the test file of the antiviruses. The file itself is never written.
const EICAR: &str = "275a021bbfb6489e54d471899f7db9d1663fc695ec2fe2a2c4538aabf651fd0f";
const FLAGGED: &str = r#"{"data":{"attributes":{"last_analysis_date":1700000000,
    "last_analysis_stats":{"malicious":61,"suspicious":1,"undetected":6,"harmless":0,"timeout":2}}}}"#;
const QUIET: &str = r#"{"data":{"attributes":{"last_analysis_date":1700000000,
    "last_analysis_stats":{"malicious":0,"suspicious":0,"undetected":70,"harmless":1}}}}"#;
const SILENT: &str = r#"{"data":{"attributes":{
    "last_analysis_stats":{"malicious":0,"suspicious":0,"undetected":0,"harmless":0}}}}"#;
const NOT_FOUND: &str = r#"{"error":{"code":"NotFoundError","message":"File not found"}}"#;

/// The false VirusTotal, a site with one program to download, and the proxy that leads to both.
struct Network {
    service: Site,
    site: Site,
    proxy: Proxy,
    content: &'static str,
}

fn address(content: &str) -> &'static str {
    let fingerprint = sha256(content.as_bytes()).unwrap();
    format!("/api/v3/files/{fingerprint}").leak()
}

impl Network {
    fn new(content: &'static str, answer: Answer) -> Self {
        let service = Site::start_secure(
            &[
                (address(content), answer),
                (
                    format!("/api/v3/files/{EICAR}").leak(),
                    Reply("200 OK", FLAGGED),
                ),
                ("/api/v3/files", Reply("200 OK", r#"{"data":{"id":"x"}}"#)),
                (
                    "/easylist/easylist.txt",
                    Reply("200 OK", "! A list\n||ads.test^"),
                ),
            ],
            untrusted(),
        );
        let site = Site::start(&[
            ("/", Page("<title>A</title><a href=/tool.exe>x</a>")),
            ("/tool.exe", Program(content)),
        ]);
        let port = site.address().port();
        let proxy = Proxy::start(&[
            (HOST, 443, service.address()),
            ("easylist.to", 443, service.address()),
            ("127.0.0.1", port, site.address()),
        ]);
        Self {
            service,
            site,
            proxy,
            content,
        }
    }

    /// A browser whose file waits for an answer.
    fn start<'a>(&self, profile: &'a Profile) -> Browser<'a> {
        let browser = profile.start();
        browser.note_failures();
        browser.open(&self.site.url("/")).click("a");
        browser.until("S.downloads[0]?.inspection?.state === 'done'");
        let ignore = json!({ "ignore": true });
        let extension = browser.blocker();
        extension.call("Security.setIgnoreCertificateErrors", ignore);
        browser
    }

    fn profile(&self) -> Profile {
        Profile::new("", self.proxy.settings())
    }

    /// Requests that the false VirusTotal received.
    fn requests(&self) -> Vec<Request> {
        self.service.requests()
    }
}

/// Writes the account of the user, with what was already asked.
fn save_account(profile: &Profile, count: u32, recent: usize) {
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
    let account = json!({
        "key": KEY, "is_on": true, "day": now / 86_400, "count": count, "recent": vec![now; recent],
    });
    let sealed = seal(account.to_string().as_bytes(), "virustotal").unwrap();
    fs::write(profile.data().join("virustotal.bin"), sealed).unwrap();
}

fn look(browser: &Browser) {
    if browser.is_native() {
        return browser.use_last_file("Look");
    }
    let interface = browser.interface();
    interface.until("document.querySelector('.file-choices button:not(:disabled)')");
    interface.click(".file-choices button");
}

fn wait(browser: &Browser, state: &str) -> Value {
    browser.until(&format!("S.downloads[0].analysis?.state === '{state}'"));
    browser.get("S.downloads[0].analysis")
}

fn failure(browser: &Browser) -> Value {
    wait(browser, "failed")["reason"].clone()
}

#[test]
fn nothing_leaves_before_the_key_and_the_click() {
    let network = Network::new("a tool", Reply("200 OK", QUIET));
    let profile = network.profile();
    let browser = network.start(&profile);
    look(&browser);
    browser.until("S.page.kind === 'settings'");
    // The settings are a page in both interfaces.
    let interface = browser.interface();
    interface.until("document.getElementById('analysis-key')");
    let submit = |key: &str| {
        interface.eval(&format!(
            "document.getElementById('analysis-key').value = '{key}',
             document.querySelector('.key-fields button').click()"
        ));
    };
    submit("not a key");
    interface
        .until("document.querySelector('.toast')?.textContent.includes('This text is not a key')");
    assert_eq!(browser.get("S.analysis.hasKey"), false);
    submit(KEY);
    browser.until("S.analysis.isOn");
    assert!(!network.proxy.was_asked(HOST, 443));

    // The harmless file borrows the fingerprint that every antivirus knows.
    browser.blocker().eval(&format!(
        "const real = fetch;
         fetch = (address, options) => real(address.replace(/[0-9a-f]{{64}}$/, '{EICAR}'), options)"
    ));
    if browser.is_native() {
        // The page of the settings covers the bars.
        browser.run("close-tab");
        wait_until("the bars", || !browser.has_page_of_the_interface());
        look(&browser);
        wait_until("the verdict", || {
            let texts = browser.names_of("FileText");
            texts.iter().any(|text| text.starts_with("62 "))
        });
    } else {
        browser.run("downloads");
        interface.until("document.querySelector('.downloads-panel')");
        look(&browser);
        interface.until("document.querySelector('.verdict.is-bad')?.textContent.includes('62')");
    }
    let mut found = wait(&browser, "report");
    let local = found["localDate"].take().as_i64().unwrap();
    // On the clock of the user, at most 14 hours away.
    assert!((local - 1_700_000_000).abs() <= 14 * 3600);
    let report = json!({
        "state": "report", "flagged": 62, "engines": 68, "date": 1_700_000_000, "localDate": null,
    });
    assert_eq!(found, report);
    let requests = network.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].path, format!("/api/v3/files/{EICAR}"));
    assert_eq!(requests[0].key.as_deref(), Some(KEY));
    assert!(requests[0].body.is_empty());

    browser.send("analysis", json!({ "action": "turn", "on": false }));
    browser.send("analysis", json!({ "action": "look", "id": 1 }));
    assert_eq!(failure(&browser), "key");
    assert_eq!(network.requests().len(), 1);

    let state = browser.get("JSON.stringify(S)");
    assert!(!state.as_str().unwrap().contains(KEY));
    assert!(!fs::read_to_string(profile.output()).unwrap().contains(KEY));
    browser.close_anyway();
    assert_eq!(holders_of(&profile.data(), KEY), [""; 0]);
}

#[test]
fn an_unknown_file_leaves_only_after_an_agreement() {
    let network = Network::new("never seen", Reply("404 Not Found", NOT_FOUND));
    let profile = network.profile();
    save_account(&profile, 0, 0);
    let browser = network.start(&profile);
    // The search comes first.
    browser.send("analysis", json!({ "action": "send", "id": 1 }));
    assert!(network.requests().is_empty());
    look(&browser);
    assert_eq!(wait(&browser, "unknown")["canSend"], true);
    if browser.is_native() {
        browser.use_last_file("AskToShare");
        browser.use_last_file("LeaveSharing");
        assert_eq!(network.service.count("/api/v3/files"), 0);
        browser.use_last_file("AskToShare");
        browser.use_last_file("Share");
    } else {
        let interface = browser.interface();
        let send = ".verdict-links button";
        interface.click(send);
        interface.until("document.querySelector('.file-choice')?.textContent.includes('share')");
        interface.click(".file-choice .form-actions button");
        interface.until("!document.querySelector('.file-choice')");
        assert_eq!(network.service.count("/api/v3/files"), 0);

        interface.click(send);
        interface.click(".file-choice .button + .button");
    }
    wait(&browser, "sent");
    let requests = network.requests();
    let sent = requests.last().unwrap();
    assert_eq!(sent.path, "/api/v3/files");
    assert_eq!(sent.key.as_deref(), Some(KEY));
    let body = String::from_utf8_lossy(&sent.body);
    assert!(body.contains(r#"name="file"; filename="file""#), "{body}");
    assert!(body.contains(&format!("\r\n\r\n{}\r\n", network.content)));
    assert!(!body.contains("tool"), "{body}");

    // The report is not ready: this is no longer an unknown file.
    look(&browser);
    wait(&browser, "unfinished");
    browser.close_anyway();
}

#[test]
fn a_file_that_changed_is_not_sent() {
    let network = Network::new("first content", Reply("404 Not Found", NOT_FOUND));
    let profile = network.profile();
    save_account(&profile, 0, 0);
    let browser = network.start(&profile);
    look(&browser);
    wait(&browser, "unknown");
    let waiting = profile.data().join("waiting");
    let file = fs::read_dir(waiting).unwrap().next().unwrap().unwrap();
    fs::write(file.path(), "other content").unwrap();
    browser.send("analysis", json!({ "action": "send", "id": 1 }));
    assert_eq!(failure(&browser), "changed");
    assert_eq!(network.service.count("/api/v3/files"), 0);
    browser.close_anyway();
}

#[test]
fn each_answer_has_its_words() {
    let other = Site::start_secure(&[("/", Page("other"))], untrusted());
    let answers = [
        (Reply("200 OK", QUIET), "report", Value::Null),
        (Reply("200 OK", SILENT), "unfinished", Value::Null),
        (Reply("200 OK", "<html>"), "failed", json!("unexpected")),
        (Reply("401 Unauthorized", "{}"), "failed", json!("key")),
        (
            Reply("429 Too Many Requests", "{}"),
            "failed",
            json!("quota"),
        ),
        (
            Reply("503 Unavailable", "{}"),
            "failed",
            json!("unexpected"),
        ),
        // Another site would receive the key.
        (Redirect(other.url("/").leak()), "failed", json!("offline")),
    ];
    for (answer, state, reason) in answers {
        let network = Network::new("a tool", answer);
        let profile = network.profile();
        save_account(&profile, 0, 0);
        let browser = network.start(&profile);
        look(&browser);
        assert_eq!(wait(&browser, state)["reason"], reason);
        let words = if browser.is_native() {
            // The texts about the file: its verdict is the last one.
            let texts = browser.names_of("FileText");
            texts.last().expect("the verdict").clone()
        } else {
            let text = "document.querySelector('.verdict').textContent";
            let words = browser.interface().eval(text);
            words.as_str().unwrap().to_owned()
        };
        let words = words.to_lowercase();
        let promises = [
            "safe",
            "clean",
            "harmless",
            "trust",
            "undefined",
            "analysis.",
        ];
        assert!(
            !promises.iter().any(|promise| words.contains(promise)),
            "{words}"
        );
        assert_eq!(network.requests().len(), 1);
        let elsewhere = other.address().port();
        assert!(!network.proxy.was_asked("127.0.0.1", elsewhere));
        browser.close_anyway();
    }
}

#[test]
fn the_limits_are_kept_without_asking() {
    let network = Network::new("a tool", Reply("200 OK", QUIET));
    let profile = network.profile();
    save_account(&profile, 10, 4);
    let browser = network.start(&profile);
    look(&browser);
    assert_eq!(failure(&browser), "minute");
    save_account(&profile, 500, 0);
    look(&browser);
    browser.until("S.downloads[0].analysis.reason === 'day'");
    assert!(!network.proxy.was_asked(HOST, 443));
    save_account(&profile, 499, 3);
    look(&browser);
    wait(&browser, "report");
    look(&browser);
    assert_eq!(failure(&browser), "day");
    assert_eq!(network.requests().len(), 1);
    browser.close_anyway();
}

#[test]
fn nothing_leaves_beside_the_proxy_or_without_a_valid_certificate() {
    let mut network = Network::new("a tool", Reply("200 OK", QUIET));
    let profile = network.profile();
    save_account(&profile, 0, 0);
    let browser = network.start(&profile);
    let extension = browser.blocker();
    let ignore = json!({ "ignore": false });
    extension.call("Security.setIgnoreCertificateErrors", ignore);
    look(&browser);
    assert_eq!(failure(&browser), "offline");
    assert!(network.proxy.was_asked(HOST, 443));
    assert!(network.requests().is_empty());

    network.proxy.cut();
    network.service.forget();
    browser.send("analysis", json!({ "action": "look", "id": 1 }));
    assert_eq!(failure(&browser), "offline");
    assert_eq!(network.service.connections(), 0);
    browser.close_anyway();
}

#[test]
fn a_question_outlives_a_crash_of_the_extension() {
    let network = Network::new("a tool", Silence);
    let profile = network.profile();
    save_account(&profile, 0, 0);
    let browser = network.start(&profile);
    look(&browser);
    let path = address(network.content);
    wait_until("the first question", || network.service.count(path) == 1);
    browser.blocker().crash();
    wait_until("the second question", || network.service.count(path) == 2);
    wait(&browser, "asking");
    browser.close_anyway();
}

#[test]
fn a_question_outlives_an_update_of_the_lists() {
    let network = Network::new("a tool", Silence);
    let profile = network.profile();
    save_account(&profile, 0, 0);
    let browser = network.start(&profile);
    look(&browser);
    let path = address(network.content);
    wait_until("the first question", || network.service.count(path) == 1);
    browser.send("update-filters", json!({}));
    wait_until("the second question", || network.service.count(path) == 2);
    wait(&browser, "asking");
    browser.close_anyway();
}
