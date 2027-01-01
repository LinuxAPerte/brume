//! The scripts of the extensions in the pages: see `src/engine/webkit/extensions`.

#[allow(dead_code)]
#[path = "../extensions/signed.rs"]
pub mod signed;

use percent_encoding::percent_decode_str;
use serde_json::{Value, json};

use self::signed::{Item, archive};
use crate::{
    desk::Desk,
    harness::wait_until,
    server::{Answer, Site},
};

/// What the script of the extension writes in the page, for the page to tell the site.
const FIRST: &str = "const fromFirst = 'first'; var secret = 'of the extension';";
const SECOND: &str = r"(async () => {
  const all = { shared: fromFirst, page: typeof pageSecret };
  const tell = (name, value) => { all[name] = value; document.documentElement.dataset.told = JSON.stringify(all); };
  tell('text', chrome.i18n.getMessage('hello', ['you']));
  tell('answer', await chrome.runtime.sendMessage({ question: 6 }));
  chrome.runtime.sendMessage({ question: 7 }, (answer) => tell('late', answer));
  chrome.runtime.onMessage.addListener((said, sender, send) => { tell('pushed', said); send(said + ' heard'); });
  const port = chrome.runtime.connect({ name: 'line' });
  port.onMessage.addListener((said) => tell('port', said));
  port.postMessage(1);
  const { count = 0 } = await chrome.storage.local.get({ count: 0 });
  await chrome.storage.local.set({ count: count + 1 });
  tell('count', (await chrome.storage.local.get('count')).count);
  tell('done', await chrome.runtime.sendMessage({ go: true }));
  for (const name of ['shared', 'kept']) {
    const image = new Image();
    image.onload = () => tell(name + 'File', true);
    image.onerror = () => tell(name + 'File', false);
    image.src = chrome.runtime.getURL(name + '/a.svg');
  }
})();";
const WORKER: &str = r"importScripts('more.js');
chrome.runtime.onMessage.addListener((said, sender, send) => {
  if (said.question === 6) return void send(said.question * more);
  if (said.question === 7) setTimeout(() => send('late'), 50);
  if (said.go) (async () => {
    const tab = sender.tab.id;
    const pushed = await chrome.tabs.sendMessage(tab, 'pushed');
    await chrome.scripting.insertCSS({ target: { tabId: tab }, css: 'h1 { color: rgb(1, 2, 3) }' });
    const [{ result }] = await chrome.scripting.executeScript({ target: { tabId: tab }, func: (a) => document.title + a, args: ['!'] });
    send({ pushed, result, site: (await (await fetch('http://127.0.0.1:' + new URL(sender.url).port + '/data')).text()).slice(-4) });
  })();
  return true;
});
const [matches, runAt] = [['http://127.0.0.1/*', 'http://localhost/*'], 'document_start'];
chrome.scripting.registerContentScripts([
  { id: 'mine', matches, js: ['mine.js'], runAt, allFrames: true },
  { id: 'page', matches, js: ['page.js'], runAt, allFrames: true, world: 'MAIN' },
]);
chrome.runtime.onConnect.addListener((port) => port.onMessage.addListener((said) => port.postMessage([port.name, said + 1])));";
const IMAGE: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='7' height='7'/>";

/// The page and its frame tell what they see. The frame is from a site that the extension did not ask for.
const PAGE: &str = r"<!doctype html><title>Home</title><h1>Title</h1><iframe></iframe><script>
var pageSecret = 1;
if (window === top) document.querySelector('iframe').src = 'http://localhost:' + location.port + '/';
setTimeout(() => {
  const look = getComputedStyle(document.querySelector('h1'));
  const seen = [typeof secret, typeof chrome, typeof fromFirst];
  const told = JSON.parse(document.documentElement.dataset.told ?? 'null');
  const added = [document.documentElement.dataset.mine, typeof ofPage, typeof ofMine];
  const all = { added, told, seen, space: look.letterSpacing, color: look.color };
  new Image().src = 'http://127.0.0.1:' + location.port + '/report?' + location.hostname + '&' + encodeURIComponent(JSON.stringify(all));
}, 6000);
</script>";

fn made() -> Vec<u8> {
    let manifest = json!({
        "manifest_version": 3, "name": "Made", "version": "1.0", "default_locale": "en",
        "permissions": ["storage", "scripting"], "host_permissions": ["http://127.0.0.1/*"],
        "background": { "service_worker": "worker.js" },
        "web_accessible_resources": [{ "resources": ["shared/*"], "matches": ["<all_urls>"] }],
        "content_scripts": [{
            "matches": ["http://127.0.0.1/*"], "js": ["first.js", "second.js"], "css": ["look.css"],
            "all_frames": true, "run_at": "document_end",
        }],
    });
    let texts = json!({ "hello": { "message": "Hello $who$", "placeholders": { "who": { "content": "$1" } } } });
    let files = [
        ("manifest.json", manifest.to_string()),
        ("_locales/en/messages.json", texts.to_string()),
        ("first.js", FIRST.into()),
        ("second.js", SECOND.into()),
        ("worker.js", WORKER.into()),
        ("more.js", "const more = 7;".into()),
        ("look.css", "h1 { letter-spacing: 3px }".into()),
        (
            "mine.js",
            "var ofMine = 1; document.documentElement.dataset.mine = typeof chrome.runtime".into(),
        ),
        ("page.js", "var ofPage = 1".into()),
        ("shared/a.svg", IMAGE.into()),
        ("kept/a.svg", IMAGE.into()),
    ];
    let items = files.map(|(name, content)| Item::new(name, content.as_bytes()));
    archive(&items)
}

/// What the page of this host saw, at each visit.
fn reports(site: &Site, host: &str) -> Vec<Value> {
    let start = format!("/report?{host}&");
    let requests = site.requests();
    let found = requests
        .iter()
        .filter_map(|it| it.path.strip_prefix(&start));
    let read =
        |it: &str| serde_json::from_str(&percent_decode_str(it).decode_utf8_lossy()).unwrap();
    found.map(read).collect()
}

#[test]
fn an_extension_has_its_own_world_its_storage_and_its_messages_only_on_its_sites() {
    let site = Site::start(&[
        ("/", Answer::Page(PAGE)),
        ("/report", Answer::Page("")),
        ("/data", Answer::Page("data")),
    ]);
    let mut desk = Desk::start(&json!({}), &site.url("/data"));
    wait_until("the first start", || site.count("/data") == 1);
    desk.add_extension(&made(), &site.url("/"));
    for visit in 1..=2 {
        wait_until("the two reports", || {
            let hosts = ["127.0.0.1", "localhost"];
            hosts.iter().all(|host| reports(&site, host).len() == visit)
        });
        let report = &reports(&site, "127.0.0.1")[visit - 1];
        let told = json!({
            "shared": "first", "page": "undefined", "text": "Hello you", "answer": 42, "late": "late",
            "pushed": "pushed", "port": ["line", 2], "count": visit, "sharedFile": true, "keptFile": false,
            "done": { "pushed": "pushed heard", "result": "Home!", "site": "data" },
        });
        assert_eq!(report["told"], told);
        assert_eq!(
            report["seen"],
            json!(["undefined", "undefined", "undefined"])
        );
        assert_eq!(report["space"], "3px");
        assert_eq!(report["color"], "rgb(1, 2, 3)");

        let elsewhere = &reports(&site, "localhost")[visit - 1];
        assert_eq!(elsewhere["told"], Value::Null);
        assert_eq!(elsewhere["added"], json!([null, "undefined", "undefined"]));
        assert_eq!(elsewhere["space"], "normal");
        assert_eq!(elsewhere["color"], "rgb(0, 0, 0)");
        if visit == 1 {
            // What it stored is still there after a new start.
            desk.start_again(&site.url("/"));
        }
    }

    // The scripts that it added are in the next page, only on its sites.
    desk.key("ctrl+r");
    wait_until("the report of the page read again", || {
        reports(&site, "127.0.0.1").len() == 3 && reports(&site, "localhost").len() == 3
    });
    let added = |host| reports(&site, host)[2]["added"].clone();
    assert_eq!(added("127.0.0.1"), json!(["object", "number", "undefined"]));
    // What the background code says goes to this page, not to the one before.
    let report = &reports(&site, "127.0.0.1")[2];
    assert_eq!(report["told"]["done"]["pushed"], "pushed heard");
    assert_eq!(added("localhost"), json!([null, "undefined", "undefined"]));

    // A bubble has no extension.
    desk.key("ctrl+shift+b");
    wait_until("the report of the bubble", || {
        reports(&site, "127.0.0.1").len() == 4
    });
    let report = &reports(&site, "127.0.0.1")[3];
    assert_eq!(report["added"], json!([null, "undefined", "undefined"]));
    assert_eq!(report["told"], Value::Null);
    assert_eq!(report["space"], "normal");
}
