//! The life of an extension that the user adds, from its file or with its link. The store is on this machine, and its key is not
//! the real one: `cargo test --features update-tests --test browser extensions::` runs these tests, and those of the stores with
//! `--features update-tests,extension-stores`.

use std::{fs, path::Path};

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};

use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN};

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    https::untrusted,
    proxy::Proxy,
    server::{Answer, Site},
    settings_pages::open_settings,
    signed::{self, Item, Signer},
};

const HOSTS: [&str; 3] = [
    "clients2.google.com",
    "clients2.googleusercontent.com",
    "chromewebstore.google.com",
];
const ASKED: &str = "/service/update2/crx";
/// Where the number of the last version is.
const LAST: &str = "/service/update2/crx?response=updatecheck";
const FILE: &str = "/crx/blobs/file";
const CARD: &str = ".extension-card";

/// Turns the pages blue, and says in its small window which tab is behind it.
fn blue(version: &str, more: Value) -> Vec<Item> {
    let mut manifest = json!({
        "manifest_version": 3,
        "name": "Blue",
        "version": version,
        "author": "The tests",
        "permissions": ["storage", "tabs"],
        "action": { "default_popup": "popup.html" },
        "options_page": "options.html",
        "background": { "service_worker": "background.js" },
        "content_scripts": [{ "matches": ["<all_urls>"], "js": ["page.js"] }],
    });
    for (key, value) in more.as_object().unwrap() {
        manifest[key] = value.clone();
    }
    let page = format!("document.documentElement.dataset.blue = '{version}'");
    [
        ("manifest.json", manifest.to_string().as_str()),
        ("page.js", &page),
        (
            "background.js",
            "chrome.runtime.onInstalled.addListener(({ reason }) => reason === 'install' && chrome.tabs.create({ url: 'options.html' }))",
        ),
        ("options.html", "<title>Options</title>the options"),
        (
            "popup.html",
            "<body style='width:260px;height:180px;margin:0'><p id=title></p><script src=popup.js></script>",
        ),
        (
            "popup.js",
            "chrome.tabs.query({ active: true, currentWindow: true }).then(([tab]) => { title.textContent = tab.title; })",
        ),
    ]
    .map(|(name, content)| Item::new(name, content.as_bytes()))
    .into()
}

struct Store {
    author: Signer,
    site: Site,
    /// Where the extension works. It is not encrypted: nobody signs the certificate of a test.
    _page: Site,
    proxy: Proxy,
}

impl Store {
    /// Gives these files one after the other, and says that the last version is this one.
    fn with(author: Signer, files: Vec<Vec<u8>>, last: &str) -> Self {
        let place = format!("https://{}{FILE}", HOSTS[1]).leak();
        let id = author.name();
        let said = format!(
            "<?xml version='1.0'?><gupdate><app appid='{id}' status='ok'><updatecheck version='{last}' status='ok'/></app></gupdate>"
        );
        let files: Vec<&'static [u8]> = files.into_iter().map(|file| &*file.leak()).collect();
        let site = Site::start_secure(
            &[
                (ASKED, Answer::Redirect(place)),
                (LAST, Answer::Bytes(said.leak().as_bytes())),
                (FILE, Answer::Successive(files.leak())),
            ],
            untrusted(),
        );
        let page = Site::start(&[("/", Answer::Page("<title>A page</title>page"))]);
        let [asked, files, pages] = HOSTS.map(|host| (host, 443, site.address()));
        let proxy = Proxy::start(&[asked, files, pages, ("a.example", 80, page.address())]);
        Self {
            author,
            site,
            _page: page,
            proxy,
        }
    }

    fn profile(&self) -> Profile {
        let mut settings = self.proxy.settings();
        settings["extensionUpdates"] = json!(false);
        settings["httpsOnly"] = json!(false);
        Profile::new("", settings)
    }

    fn link(&self) -> String {
        format!(
            "https://chromewebstore.google.com/detail/blue/{}",
            self.author.name()
        )
    }

    fn asked(&self) -> Vec<String> {
        let requests = self.site.requests().into_iter();
        let asked = requests.map(|request| request.path);
        asked
            .filter(|path| path != "/" && !path.contains("favicon"))
            .collect()
    }
}

fn latest(browser: &Browser, id: &str) -> String {
    let engine = browser.get("S.settings.engineVersion.split('.')[0]");
    let engine = engine.as_str().unwrap();
    format!("{LAST}&acceptformat=crx3&prodversion={engine}.0.0.0&x=id%3D{id}%26v%3D0.0.0.0%26uc")
}

fn signed(author: &Signer, items: &[Item]) -> Vec<u8> {
    signed::crx(
        &author.id(),
        &[author, &Signer::store()],
        &signed::archive(items),
    )
}

/// The certificate of the false store, which nobody has signed, is accepted first.
fn start(profile: &Profile) -> Browser<'_> {
    let browser = profile.start_with(&["--web"]);
    let ignore = json!({ "ignore": true });
    browser
        .blocker()
        .call("Security.setIgnoreCertificateErrors", ignore);
    browser
}

fn add(browser: &Browser, link: &str) {
    browser.send("add-extension", json!({ "link": link }));
    browser.until("S.extension.adding?.step === 'asking'");
    browser.interface().click("#accept-extension");
    browser.until("S.extensions.length === 1 && !S.extension.adding");
}

fn add_file(browser: &Browser, file: &[u8]) {
    let file = BASE64_STANDARD.encode(file);
    browser.send("add-extension-file", json!({ "file": file }));
    browser.until("S.extension.adding?.step === 'asking'");
    browser.interface().click("#accept-extension");
    browser.until("S.extensions.length === 1 && !S.extension.adding");
}

/// Reads the card, and says yes.
fn accept(browser: &Browser, profile: &Profile, said: &str) {
    let card = text(browser, CARD);
    for said in ["Blue", said] {
        assert!(card.contains(said), "{card}");
    }
    let rights = browser.get("S.extension.adding.rights.list");
    assert_eq!(rights, json!(["all-pages", "tabs"]));
    // Nothing is there before the answer, and Enter does not give it.
    browser.press(&[], VK_RETURN, "true");
    assert_eq!(
        browser.get("[S.extensions.length, S.extension.adding.step]"),
        json!([0, "asking"])
    );
    assert!(!profile.data().join("extensions").exists());

    browser.interface().click("#accept-extension");
    browser.until("S.extensions.length === 1 && !S.extension.adding");
    browser.until("document.querySelector('#extensions-button')");
}

/// From the answer to the moment when the user takes the extension away.
fn live(profile: &Profile, browser: Browser, id: &str) {
    // The page that it opens when it is added stays behind.
    browser.until("S.tabs.list.some((tab) => tab.url.endsWith('/options.html'))");
    assert!(
        !browser
            .get("S.page.url ?? ''")
            .as_str()
            .unwrap()
            .contains("options")
    );

    assert_eq!(color(&browser), json!("1.0"));
    browser.send("open-extension", json!({ "id": id }));
    browser.until("S.extension.window?.size");
    let size = browser.get("[S.extension.window.size.width, S.extension.window.size.height]");
    assert_eq!(size, json!([260, 180]));
    let popup = browser.page(&format!("chrome-extension://{id}/popup.html"));
    popup.until("title.textContent");
    assert_eq!(popup.eval("title.textContent"), json!("A page"));
    browser.press(&[], VK_ESCAPE, "!S.extension.window && !V.panel");
    // With a click beside it, its card fades while the page is already gone.
    browser.send("open-extension", json!({ "id": id }));
    browser.until("S.extension.window?.size");
    let interface = browser.interface();
    interface.until("document.querySelector('.backdrop')");
    interface.eval("document.querySelector('.backdrop').onpointerdown({})");
    browser.until("!S.extension.window && !V.panel");
    browser.close();

    let browser = start(profile);
    browser.until("S.extensions[0]?.isBroken === false");
    assert_eq!(color(&browser), json!("1.0"));
    // It was added once: its page does not come back.
    let pages =
        browser.get("S.tabs.list.filter((tab) => tab.url.endsWith('/options.html')).length");
    assert_eq!(pages, json!(0));

    browser.send("turn-extension", json!({ "id": id, "isOn": false }));
    wait_until("the page follows", || color(&browser) == json!(null));
    browser.send("turn-extension", json!({ "id": id, "isOn": true }));
    wait_until("the page follows", || color(&browser) == json!("1.0"));
    browser.send("remove-extension", json!({ "id": id }));
    browser.until("!S.extensions.length && !document.querySelector('#extensions-button')");
    wait_until("the page follows", || color(&browser) == json!(null));
    browser.close();
}

fn color(browser: &Browser) -> Value {
    let page = browser.open("http://a.example/");
    page.until("document.readyState === 'complete'");
    page.eval("document.documentElement.dataset.blue ?? null")
}

fn text(browser: &Browser, selector: &str) -> String {
    let text = browser.get(&format!("document.querySelector('{selector}').innerText"));
    text.as_str().unwrap().replace('\u{a0}', " ")
}

#[test]
fn an_extension_is_added_with_its_file_and_stays() {
    let author = Signer::new();
    let file = signed(&author, &blue("1.0", json!({})));
    let store = Store::with(author, vec![], "1.0");
    let profile = store.profile();
    let browser = start(&profile);
    let file = BASE64_STANDARD.encode(file);
    browser.send("add-extension-file", json!({ "file": file }));
    browser.until("S.extension.adding?.step === 'asking'");
    accept(&browser, &profile, "version 1.0");
    live(&profile, browser, &store.author.name());
    assert!(store.asked().is_empty());
}

#[test]
#[cfg_attr(
    not(feature = "extension-stores"),
    ignore = "this program never asks the stores"
)]
fn an_extension_is_added_with_its_link_and_stays() {
    let author = Signer::new();
    let file = signed(&author, &blue("1.0", json!({})));
    let store = Store::with(author, vec![file], "1.0");
    let id = store.author.name();
    let profile = store.profile();
    let browser = start(&profile);
    assert_eq!(
        browser.get("document.querySelector('#extensions-button')"),
        json!(null)
    );

    browser.send("add-extension", json!({ "link": store.link() }));
    browser.until("S.extension.adding?.step === 'asking'");
    accept(
        &browser,
        &profile,
        "The tests, Chrome Web Store, version 1.0",
    );
    let asked = store.asked();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked[0].contains(&format!("id%3D{id}%26")), "{asked:?}");
    assert_eq!(asked[1], FILE);
    live(&profile, browser, &id);
}

#[test]
#[cfg_attr(
    not(feature = "extension-stores"),
    ignore = "this program never asks the stores"
)]
fn a_file_that_the_store_did_not_sign_is_refused() {
    let author = Signer::new();
    let archive = signed::archive(&blue("1.0", json!({})));
    let alone = signed::crx(&author.id(), &[&author], &archive);
    let other = Signer::new();
    let wrong = signed(&other, &blue("1.0", json!({})));
    let mut changed = signed(&author, &blue("1.0", json!({})));
    let middle = changed.len() - 40;
    changed[middle] ^= 1;
    let store = Store::with(author, vec![alone, wrong, changed], "1.0");
    let profile = store.profile();
    let browser = start(&profile);
    for why in ["not-from-store", "other-extension", "signature"] {
        browser.send("add-extension", json!({ "link": store.link() }));
        browser.until("S.extension.adding?.step === 'refused'");
        assert_eq!(browser.get("S.extension.adding.why.code"), json!(why));
        browser.press(&[], VK_ESCAPE, "!S.extension.adding && !V.panel");
    }
    assert!(!profile.data().join("extensions").exists());
    browser.close();
}

#[test]
#[cfg_attr(
    not(feature = "extension-stores"),
    ignore = "this program never asks the stores"
)]
fn an_update_that_asks_for_more_waits_for_an_answer() {
    let author = Signer::new();
    let files = [
        ("1.0", json!({})),
        ("2.0", json!({ "description": "Better" })),
    ]
    .map(|(version, more)| signed(&author, &blue(version, more)));
    let store = Store::with(author, files.into(), "2.0");
    let id = store.author.name();
    let profile = store.profile();
    let browser = start(&profile);
    add(&browser, &store.link());
    browser.set("extensionUpdates", json!(true));
    wait_until("the store is asked", || store.asked().len() == 5);
    assert_eq!(store.asked()[2], latest(&browser, &id));
    let written = profile.data().join("extensions").join(&id).join("2.0.json");
    wait_until("the update is written", || written.exists());
    // The former one runs until the end.
    assert_eq!(color(&browser), json!("1.0"));
    // Once a day at most.
    browser.set("extensionUpdates", json!(false));
    browser.set("extensionUpdates", json!(true));
    assert_eq!(color(&browser), json!("1.0"));
    assert_eq!(store.asked().len(), 5);
    browser.close();

    let browser = start(&profile);
    browser.until("S.extensions[0]?.isBroken === false && S.extensions[0].version === '2.0'");
    assert_eq!(color(&browser), json!("2.0"));
    assert!(!written.with_file_name("1.0").exists());
    browser.close();
}

#[test]
#[cfg_attr(
    not(feature = "extension-stores"),
    ignore = "this program never asks the stores"
)]
fn a_newer_version_with_more_rights_is_a_question() {
    let author = Signer::new();
    let more = json!({ "permissions": ["storage", "tabs", "cookies"], "host_permissions": ["<all_urls>"] });
    let newer = signed(&author, &blue("2.0", more));
    let files = vec![
        signed(&author, &blue("1.0", json!({}))),
        newer.clone(),
        newer,
    ];
    let store = Store::with(author, files, "2.0");
    let id = store.author.name();
    let profile = store.profile();
    let browser = start(&profile);
    add(&browser, &store.link());
    browser.set("extensionUpdates", json!(true));
    browser.until("S.extensions[0].waiting === '2.0'");
    let folder = profile.data().join("extensions").join(&id);
    assert!(!folder.join("2.0").exists());
    browser.close();

    let browser = start(&profile);
    browser.until("S.extensions[0]?.isBroken === false");
    assert_eq!(color(&browser), json!("1.0"));
    browser.send("show-extension-update", json!({ "id": id }));
    browser.until("S.extension.adding?.step === 'asking' && S.extension.adding.isUpdate");
    assert_eq!(
        browser.get("S.extension.adding.rights.list.includes('cookies')"),
        json!(true)
    );
    browser.interface().click("#accept-extension");
    browser.until("!S.extension.adding && !S.extensions[0].waiting");
    browser.close();

    let browser = start(&profile);
    browser.until("S.extensions[0]?.isBroken === false && S.extensions[0].version === '2.0'");
    assert_eq!(color(&browser), json!("2.0"));
    browser.close();
}

/// The field of the settings, with what a person can paste there.
#[test]
#[cfg_attr(
    not(feature = "extension-stores"),
    ignore = "this program never asks the stores"
)]
fn what_cannot_be_added_is_explained() {
    let author = Signer::new();
    let old = signed(&author, &blue("1.0", json!({ "manifest_version": 2 })));
    let greedy = signed(&author, &blue("1.0", json!({ "permissions": ["proxy"] })));
    let store = Store::with(author, vec![old, greedy], "1.0");
    let profile = store.profile();
    let browser = start(&profile);
    open_settings(&browser, "Extensions");
    let link = store.link();
    let pasted = [
        ("hello", "link"),
        (
            "https://addons.mozilla.org/fr/firefox/addon/darkreader/",
            "firefox",
        ),
        (&link, "too-old"),
        (&link, "permission"),
    ];
    for (text, why) in pasted {
        let page = browser.interface();
        page.click("#extension-link");
        page.type_text(text);
        page.click(".extension-form [type=submit]");
        browser.until("S.extension.adding?.step === 'refused'");
        assert_eq!(browser.get("S.extension.adding.why.code"), json!(why));
        browser.press(&[], VK_ESCAPE, "!S.extension.adding && !V.panel");
    }
    browser.close();
}

#[test]
fn a_file_from_the_disk_says_that_no_store_checked_it() {
    let store = Store::with(Signer::new(), vec![vec![]], "1.0");
    let profile = store.profile();
    let browser = start(&profile);
    let archive = signed::archive(&blue("1.0", json!({})));
    let file = BASE64_STANDARD.encode(&archive);
    open_settings(&browser, "Extensions");
    browser.get(&format!(
        "(() => {{
           const files = new DataTransfer();
           files.items.add(new File([Uint8Array.fromBase64('{file}')], 'blue.zip'));
           const page = document.querySelector('.extensions-page');
           const drop = (type) => page.dispatchEvent(new DragEvent(type, {{ dataTransfer: files, bubbles: true, cancelable: true }}));
           drop('dragover'); drop('drop');
           return 1;
         }})()"
    ));
    browser.until("S.extension.adding?.step === 'asking'");
    assert_eq!(
        browser.get("S.extension.adding.source"),
        json!("not-verified")
    );
    assert!(
        browser
            .get("document.querySelector('.extension-proof.is-warning') !== null")
            .as_bool()
            .unwrap()
    );
    browser.interface().click("#accept-extension");
    browser.until("S.extensions[0]?.isBroken === false && !S.extension.adding");
    assert_eq!(color(&browser), json!("1.0"));
    assert_eq!(store.asked(), [""; 0]);
    browser.close();
}

/// An extension that a trial of Brume took from a store stays, and nothing is asked for it.
#[test]
#[cfg_attr(feature = "extension-stores", ignore = "this program asks the stores")]
fn without_the_stores_nobody_is_asked() {
    let author = Signer::new();
    let file = signed(&author, &blue("1.0", json!({})));
    let store = Store::with(author, vec![file.clone()], "2.0");
    let id = store.author.name();
    let profile = store.profile();
    let browser = start(&profile);
    add_file(&browser, &file);
    browser.close();

    let change = |path: &Path, change: &dyn Fn(&mut Value)| {
        let mut content = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        change(&mut content);
        fs::write(path, content.to_string()).unwrap();
    };
    let card = profile.data().join("extensions").join(&id).join("1.0.json");
    change(&card, &|card| card["source"] = json!({ "store": "chrome" }));
    change(&profile.data().join("settings.json"), &|settings| {
        settings["extensions"][0]["waiting"] = json!("2.0");
        settings["extensionUpdates"] = json!(true);
        settings["extensionsChecked"] = json!(0);
    });
    let browser = start(&profile);
    browser
        .until("S.extensions[0]?.isBroken === false && S.extensions[0].source.store === 'chrome'");
    browser.set("extensionUpdates", json!(false));
    browser.set("extensionUpdates", json!(true));
    browser.send("show-extension-update", json!({ "id": id }));
    assert_eq!(color(&browser), json!("1.0"));

    // The page of another one in the store is a page like any other.
    let other = store.link().replace(&id, &"a".repeat(32));
    browser.send("navigate", json!({ "input": other }));
    browser.until("S.page.url.includes('chromewebstore') && !S.page.loading");
    assert_eq!(
        browser.get("[S.extension.adding, document.querySelector('#add-extension-button')]"),
        json!([null, null])
    );
    browser.send("add-extension", json!({ "link": other }));
    browser.until("S.extension.adding?.step === 'refused'");
    browser.send("forget-extension", json!({}));
    browser.until("!S.extension.adding");

    open_settings(&browser, "Extensions");
    browser.until("document.querySelector('.extension-line')");
    assert_eq!(
        browser.get(
            "document.querySelectorAll('#extension-link, #extension-updates, .extension-waiting').length"
        ),
        json!(0)
    );
    let said = text(&browser, ".extension-form");
    assert!(said.contains("Add from a file"), "{said}");
    let asked = store.asked();
    assert!(
        asked.iter().all(|path| path.starts_with("/detail/")),
        "{asked:?}"
    );
    browser.close();
}

/// Its code turns in circles as soon as a page is there. The interface says it beside the switch that ends it.
#[test]
fn an_extension_that_no_longer_answers_is_seen_and_turned_off() {
    let author = Signer::new();
    let busy = json!({
        "background": { "service_worker": "busy.js" },
        "content_scripts": [{ "matches": ["<all_urls>"], "js": ["page.js", "go.js"] }],
    });
    let mut items = blue("1.0", busy);
    for (name, code) in [
        ("go.js", "chrome.runtime.sendMessage('go')"),
        (
            "busy.js",
            "chrome.runtime.onMessage.addListener(() => { while (true); })",
        ),
    ] {
        items.push(Item::new(name, code.as_bytes()));
    }
    let file = signed(&author, &items);
    let store = Store::with(author, vec![], "1.0");
    let id = store.author.name();
    let profile = store.profile();
    let browser = start(&profile);
    add_file(&browser, &file);
    assert_eq!(browser.get("S.extensions[0].isSilent"), json!(false));

    assert_eq!(color(&browser), json!("1.0"));
    open_settings(&browser, "Extensions");
    browser.until("S.extensions[0].isSilent");
    let line = text(&browser, ".extension-line p");
    assert!(line.contains("no longer answers"), "{line}");
    browser
        .interface()
        .click(&format!("#extension-{id}-switch"));
    browser.until("!S.extensions[0].isOn && !S.extensions[0].isSilent");
    browser.run("close-tab");
    wait_until("the page follows", || color(&browser) == json!(null));
    browser.close();
}
