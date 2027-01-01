//! The new versions of Brume, on a GitHub of this machine. As for VirusTotal, the Mullvad mode makes sure of it: every
//! request goes to a proxy that does not lead to the real one. The addresses are those of the real program, and only the
//! key is not: `cargo test --features update-tests --test browser updates::` runs the tests that need it.

use serde_json::json;

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    https::untrusted,
    platform::hash::sha256,
    proxy::Proxy,
    server::{Answer, Request, Site},
    settings_pages::open_settings,
};

/// The ones that need a version that the program accepts.
#[cfg(feature = "update-tests")]
mod accepted;
#[cfg(feature = "update-tests")]
mod forged;

const LIST: &str = "/repos/LinuxAPerte/brume/releases";
const FILES: &str = "/LinuxAPerte/brume/releases/download/v9.0.0";
const VERSION: &str = "9.0.0";
const SETUP: &str = "brume-9.0.0-setup.exe";
const HOSTS: [&str; 3] = [
    "api.github.com",
    "github.com",
    "release-assets.githubusercontent.com",
];

/// What the false GitHub publishes. The key of the tests signs it.
struct Published {
    /// The version of the list.
    listed: &'static str,
    /// The version of the manifest.
    signed: &'static str,
    setup: &'static [u8],
    /// What the site gives instead.
    given: Answer,
    /// Where the requests for the installer and for the manifest go.
    store: String,
    changes_the_manifest: bool,
}

impl Published {
    fn new(setup: &'static [u8]) -> Self {
        Self {
            listed: VERSION,
            signed: VERSION,
            setup,
            given: Answer::Bytes(setup),
            store: format!("https://{}/store", HOSTS[2]),
            changes_the_manifest: false,
        }
    }
}

struct GitHub {
    site: Site,
    proxy: Proxy,
}

impl GitHub {
    fn without_a_version() -> Self {
        Self::serve(&[])
    }

    fn with(published: Published) -> Self {
        let secret = minisign::SecretKeyBox::from_string(include_str!("../updates/test.key"));
        let secret = secret.unwrap().into_unencrypted_secret_key().unwrap();
        let version = published.signed;
        let mut manifest = json!({
            "version": version,
            "notes": { "fr": ["Un", "Deux", "Trois"], "en": ["One", "Two", "Three"] },
            "files": [{
                "name": format!("brume-{version}-setup.exe"),
                "size": published.setup.len(),
                "sha256": sha256(published.setup).unwrap(),
            }],
        })
        .to_string();
        let comment = format!("brume {version}");
        let signature = minisign::sign(None, &secret, manifest.as_bytes(), Some(&comment), None);
        if published.changes_the_manifest {
            manifest = manifest.replace("Trois", "Quatre");
        }
        let names = ["update.json", "update.json.minisig", SETUP];
        let assets = names.map(|name| {
            json!({ "name": name, "browser_download_url": format!("https://{}{FILES}/{name}", HOSTS[1]) })
        });
        let tag = format!("v{}", published.listed);
        let list = json!([{ "tag_name": tag, "prerelease": true, "assets": assets }]);
        let contents = [
            Answer::Bytes(manifest.leak().as_bytes()),
            Answer::Bytes(signature.unwrap().into_string().leak().as_bytes()),
            published.given,
        ];
        let mut answers = vec![(LIST, Answer::Reply("200 OK", list.to_string().leak()))];
        for (name, content) in names.into_iter().zip(contents) {
            let place = format!("{}/{name}", published.store).leak();
            answers.push((format!("{FILES}/{name}").leak(), Answer::Redirect(place)));
            answers.push((format!("/store/{name}").leak(), content));
        }
        Self::serve(&answers)
    }

    fn serve(answers: &[(&'static str, Answer)]) -> Self {
        let site = Site::start_secure(answers, untrusted());
        let proxy = Proxy::start(&HOSTS.map(|host| (host, 443, site.address())));
        Self { site, proxy }
    }

    fn profile(&self) -> Profile {
        Profile::new("", self.proxy.settings())
    }

    /// A browser that looks for a version by itself. The setting comes after the start: the certificate of the false
    /// GitHub, which nobody has signed, must be accepted before.
    fn start<'a>(&self, profile: &'a Profile) -> Browser<'a> {
        let browser = start(profile);
        browser.set("updateCheck", json!(true));
        browser
    }

    fn asked(&self) -> Vec<String> {
        let requests = self.site.requests().into_iter();
        requests.map(|request| request.path).collect()
    }
}

fn start(profile: &Profile) -> Browser<'_> {
    let browser = profile.start_with(&["--web"]);
    let ignore = json!({ "ignore": true });
    let extension = browser.blocker();
    extension.call("Security.setIgnoreCertificateErrors", ignore);
    browser
}

const IS_IDLE: &str = "S.update.phase === 'idle' && (S.update.checked || S.update.trouble)";
/// What could disturb the user.
const SHOWN: &str = "[S.update.isShown, V.toast ?? null, document.querySelector('[data-news]')]";

#[test]
fn a_project_without_a_version_says_nothing() {
    let github = GitHub::without_a_version();
    let profile = github.profile();
    let browser = github.start(&profile);
    browser.until(IS_IDLE);
    assert_eq!(browser.get("S.update.trouble"), json!(null));
    assert_eq!(browser.get(SHOWN), json!([false, null, null]));
    assert_eq!(github.asked(), [LIST]);
    browser.close();
}

#[test]
fn a_search_says_nothing_of_the_user() {
    let github = GitHub::without_a_version();
    let profile = github.profile();
    let browser = start(&profile);
    // The user is known on GitHub.
    let cookie = json!({
        "name": "who", "value": "me", "domain": ".github.com", "path": "/", "secure": true, "sameSite": "None",
    });
    let extension = browser.blocker();
    let answer = extension.call("Network.setCookie", cookie);
    assert_eq!(answer["success"], true);
    let place = json!({ "urls": [format!("https://{}{LIST}", HOSTS[0])] });
    let known = extension.call("Network.getCookies", place);
    assert_eq!(known["cookies"][0]["value"], "me");
    browser.set("updateCheck", json!(true));
    browser.until(IS_IDLE);
    let requests = github.site.requests();
    assert_eq!(requests.len(), 1);
    for Request { headers, body, .. } in requests {
        let mut names: Vec<_> = headers.keys().map(String::as_str).collect();
        // Sent for every page too: the engine, its languages, and what it accepts.
        names.retain(|name| !name.starts_with("sec-") && !name.starts_with("accept"));
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "cache-control",
                "connection",
                "host",
                "pragma",
                "user-agent"
            ]
        );
        // The number of the extension comes from the folder of the user.
        let text = format!("{headers:?}");
        assert!(!text.contains("chrome-extension"), "{text}");
        assert!(body.is_empty());
    }
    browser.close();
}

#[test]
fn without_internet_nothing_is_shown() {
    let mut github = GitHub::without_a_version();
    let mut settings = github.proxy.settings();
    settings["updateCheck"] = true.into();
    github.proxy.cut();
    let profile = Profile::new("", settings);
    let browser = start(&profile);
    // It has looked as soon as it was ready.
    browser.until("S.update.trouble === 'offline'");
    assert_eq!(browser.get(SHOWN), json!([false, null, null]));
    // The button of the settings works once the network is back.
    github.proxy.restore();
    browser.send("check-updates", json!({}));
    browser.until("S.update.checked && !S.update.trouble");
    browser.close();
}

#[test]
fn nothing_is_asked_while_the_setting_is_off() {
    let github = GitHub::without_a_version();
    let profile = github.profile();
    let browser = start(&profile);
    assert_eq!(
        browser.get("[S.update.phase, S.update.checked]"),
        json!(["idle", null])
    );
    assert_eq!(github.asked(), [""; 0]);
    assert!(!github.proxy.was_asked(HOSTS[0], 443));
    // Only the user asks.
    browser.send("check-updates", json!({}));
    browser.until(IS_IDLE);
    assert_eq!(github.asked(), [LIST]);
    browser.close();
}

/// The same choices, in the settings of the style that the browser has.
fn look_for_a_version_and_stop_it(browser: &Browser, github: &GitHub) {
    browser.until(IS_IDLE);
    let interface = open_settings(browser, "About");
    let button = ".option > .update-actions .button";
    interface.until(&format!("document.querySelector('{button}:enabled')"));
    interface.eval("document.querySelector('#update-check').scrollIntoView({ behavior: 'instant', block: 'center' })");
    interface.click(button);
    wait_until("the list is read again", || github.asked().len() == 2);
    // What the row says changes its height.
    browser.until(IS_IDLE);
    interface.click("#update-check");
    browser.until("!S.settings.updateCheck");
}

#[test]
fn the_settings_look_for_a_version_and_can_stop_it() {
    let github = GitHub::without_a_version();
    let profile = github.profile();
    let browser = github.start(&profile);
    look_for_a_version_and_stop_it(&browser, &github);
    browser.close();
}

#[test]
fn the_simple_settings_look_for_a_version_and_can_stop_it() {
    let github = GitHub::without_a_version();
    let profile = github.profile();
    let browser = github.start(&profile);
    browser.until(IS_IDLE);
    browser.set("style", json!("simple"));
    browser.run("settings");
    browser
        .interface()
        .until("document.querySelector('.settings-page.is-home .home-card')");
    look_for_a_version_and_stop_it(&browser, &github);
    browser.close();
}

#[test]
fn a_version_that_is_sent_to_another_site_is_refused() {
    let elsewhere = Site::start(&[]);
    let github = GitHub::with(Published {
        store: elsewhere.url("/store"),
        ..Published::new(b"MZ")
    });
    let profile = github.profile();
    let browser = github.start(&profile);
    browser.until("S.update.trouble === 'address'");
    assert_eq!(browser.get(SHOWN), json!([false, null, null]));
    assert_eq!(elsewhere.connections(), 0);
    assert!(!github.proxy.hosts().contains("127.0.0.1"));
    assert_eq!(github.asked().len(), 2);
    browser.close();
}

/// The program that is given to people does not know this key.
#[cfg(not(feature = "update-tests"))]
#[test]
fn a_version_signed_with_the_key_of_the_tests_is_refused() {
    let github = GitHub::with(Published::new(b"MZ"));
    let profile = github.profile();
    let browser = github.start(&profile);
    browser.until("S.update.trouble === 'signature'");
    assert_eq!(browser.get(SHOWN), json!([false, null, null]));
    assert!(github.asked().iter().all(|path| !path.contains("setup")));
    browser.close();
}
