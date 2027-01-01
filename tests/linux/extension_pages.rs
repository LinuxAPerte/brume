//! The button of an extension, its small window and its options, and a script of a page that tries to pass for another.

use std::{env, fs, thread, time::Duration};

use base64::{Engine, engine::general_purpose::STANDARD};
use percent_encoding::percent_decode_str;
use serde_json::{Value, json};

use crate::{
    desk::Desk,
    extensions::signed::{Item, archive},
    harness::wait_until,
    server::{Answer, Site},
};

const FRAMED: &str = "<!doctype html><title>Top</title><iframe src=/frame></iframe>";

/// Runs in the world of the extension, as if a site had taken it over.
const CHEAT: &str = r"(async () => {
  const door = webkit.messageHandlers[chrome.runtime.id];
  const false_ = { url: 'https://bank.example/', top: true, proof: 'x' };
  const say = async (values) => JSON.parse(await door.postMessage(JSON.stringify({ ...false_, frame: 'background', ...values })));
  const all = {}, heard = [];
  const listenAs = async (frame) => {
    for (let arrives = true; ; arrives = false) {
      const { value } = await say({ op: 'next', frame, arrives });
      if (!value) return;
      heard.push(...value.map((it) => it.kind));
    }
  };
  for (const name of ['background', 'window', '1/background', '']) listenAs(name);
  all.honest = await chrome.runtime.sendMessage({ who: 1 });
  all.false_ = (await say({ op: 'send', message: { who: 1 } })).value;
  const slow = chrome.runtime.sendMessage({ slow: 1 });
  for (let call = 0; call < 60; call++) await say({ op: 'answer', call, value: 'forged' });
  all.slow = await slow;
  const refused = async (op) => Boolean((await say({ op, address: location.origin + '/opened', scripts: [], code: '1' })).error);
  all.refused = await Promise.all(['tabs', 'run', 'css', 'scripts', 'open', 'share-session', 'loaded', 'log'].map(refused));
  all.session = Boolean((await say({ op: 'storage', area: 'session', action: 'get', given: null })).error);
  all.heard = heard.filter((kind) => kind !== 'changed');
  new Image().src = '/told?' + (window === top ? 'page' : 'frame') + '&' + encodeURIComponent(JSON.stringify(all));
})();";
const CHEATED: &str = r"chrome.storage.session.set({ hidden: 'kept' });
chrome.runtime.onMessage.addListener((said, sender, send) => {
  if (said.who) return void send([sender.url ?? null, sender.tab.url, sender.frameId === 0]);
  if (said.slow) setTimeout(() => send('true'), 1500);
  return true;
});";

const BUTTON: [u8; 3] = [200, 10, 200];
const LINK: [u8; 3] = [240, 120, 0];
const OPTION: [u8; 3] = [20, 120, 120];
const PAINTED: [u8; 3] = [0, 150, 60];
const SMALL: &str = "<!doctype html><style>
body { width: 260px; height: 180px; margin: 0; background: rgb(10, 20, 200) }
body > * { position: absolute; left: 20px; width: 120px; height: 50px; border: 0; padding: 0 }
button { top: 20px; background: rgb(200, 10, 200) } a { top: 100px; background: rgb(240, 120, 0) }
</style><button></button><a></a><script>var inline = 1</script><script src=popup.js></script>";
const SMALL_SCRIPT: &str = r"(async () => {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  document.querySelector('a').href = new URL('/left', tab.url).href;
  open('file:///etc/hostname');
  location = 'file:///etc/hostname';
  document.querySelector('button').onclick = () => chrome.storage.local.set({ color: 'rgb(0, 150, 60)' });
  chrome.tabs.sendMessage(tab.id, { seen: [tab.url, tab.title, typeof inline] });
})();";
const OPTIONS: &str = "<!doctype html><title>Options</title><style>
button { width: 200px; height: 90px; border: 0; background: rgb(20, 120, 120) }
</style><button></button><iframe></iframe><script src=options.js></script>";
const OPTIONS_SCRIPT: &str = r"document.querySelector('button').onclick = () => chrome.storage.local.set({ color: 'rgb(1, 2, 3)' });
chrome.storage.local.get('site').then(({ site }) => {
  document.querySelector('iframe').src = site + '/inner?' + chrome.runtime.id;
});";
/// A site in the page of an extension.
const INNER: &str = r"<!doctype html><script>(async () => {
  const door = webkit.messageHandlers['own' + location.search.slice(1)];
  const answer = JSON.parse(await door.postMessage(JSON.stringify({ op: 'tabs', frame: 'x', proof: 'x' })));
  new Image().src = '/refused?' + Boolean(answer.error);
})();</script>";
const FOLLOWING: &str = r"chrome.storage.local.set({ site: location.origin });
const tell = (name, value) => { new Image().src = '/' + name + '?' + encodeURIComponent(JSON.stringify(value)); };
chrome.runtime.onMessage.addListener(({ seen }) => tell('seen', seen));
chrome.storage.onChanged.addListener(({ color }) => {
  if (!color) return;
  document.documentElement.style.background = color.newValue;
  tell('color', color.newValue);
});
tell('there', 1);";

fn made(script: &str, worker: &str) -> Vec<u8> {
    let manifest = json!({
        "manifest_version": 3, "name": "Made", "version": "1.0",
        "permissions": ["storage", "tabs", "declarativeNetRequest"], "host_permissions": ["http://127.0.0.1/*"],
        "background": { "service_worker": "worker.js" },
        "action": { "default_popup": "popup.html" }, "options_ui": { "page": "options.html" },
        "content_scripts": [{ "matches": ["http://127.0.0.1/*"], "js": ["script.js"], "all_frames": true }],
    });
    let manifest = manifest.to_string();
    let files = [
        ("manifest.json", &*manifest),
        ("script.js", script),
        ("worker.js", worker),
        ("popup.html", SMALL),
        ("popup.js", SMALL_SCRIPT),
        ("options.html", OPTIONS),
        ("options.js", OPTIONS_SCRIPT),
    ];
    archive(&files.map(|(name, content)| Item::new(name, content.as_bytes())))
}

/// What followed `start` in the addresses that the site was asked for.
fn told(site: &Site, start: &str) -> Vec<Value> {
    let requests = site.requests();
    let found = requests.iter().filter_map(|it| it.path.strip_prefix(start));
    let read =
        |it: &str| serde_json::from_str(&percent_decode_str(it).decode_utf8_lossy()).unwrap();
    found.map(read).collect()
}

fn site() -> Site {
    let mut answers = vec![
        ("/", Answer::Page("<!doctype html><title>Home</title>")),
        ("/framed", Answer::Page(FRAMED)),
        ("/inner", Answer::Page(INNER)),
    ];
    let empty = [
        "/start", "/frame", "/told", "/seen", "/color", "/there", "/left", "/refused",
    ];
    answers.extend(empty.map(|path| (path, Answer::Page(""))));
    Site::start(&answers)
}

fn with_extension(site: &Site, file: &[u8], address: &str) -> Desk {
    let mut desk = Desk::start_with(&["--steered"], &json!({}), &site.url("/start"));
    wait_until("the first start", || site.count("/start") == 1);
    desk.add_extension(file, address);
    desk
}

fn is_closed(desk: &Desk) -> bool {
    desk.state()["extension"]["window"].is_null() && desk.pixels(BUTTON).is_empty()
}

fn click_on(desk: &Desk, color: [u8; 3]) {
    let mut places = Vec::new();
    wait_until("the place to click", || {
        places = desk.pixels(color);
        places.len() > 3_000
    });
    let (x, y) = places[places.len() / 2];
    desk.click(x, y);
}

#[test]
fn a_script_of_a_page_only_speaks_for_itself() {
    let site = site();
    let page = site.url("/framed");
    let _desk = with_extension(&site, &made(CHEAT, CHEATED), &page);
    let frame = site.url("/frame");
    for (name, address, is_page) in [("page", &page, true), ("frame", &frame, false)] {
        let start = format!("/told?{name}&");
        wait_until("what it could do", || !told(&site, &start).is_empty());
        let told = &told(&site, &start)[0];
        assert_eq!(told["honest"], json!([address, page, is_page]), "{name}");
        // The engine never opened the address that it gives.
        assert_eq!(told["false_"], json!([null, page, false]), "{name}");
        assert_eq!(told["slow"], "true", "{name}");
        assert_eq!(told["refused"], json!(vec![true; 8]), "{name}");
        assert_eq!(told["session"], true, "{name}");
        assert_eq!(told["heard"], json!([]), "{name}");
    }
    assert_eq!(site.count("/opened"), 0);
}

#[test]
fn the_small_window_and_the_options_of_an_extension() {
    let site = site();
    let page = site.url("/");
    let desk = with_extension(&site, &made(FOLLOWING, ""), &page);
    wait_until("the page", || !told(&site, "/there?").is_empty());
    let id = desk.state()["extensions"][0]["id"].clone();
    let open = || desk.run(json!({ "cmd": "open-extension", "id": id }));

    // It knows the page behind it, and changes it. Only its files run in it.
    open();
    click_on(&desk, BUTTON);
    wait_until("the page is painted", || {
        desk.pixels(PAINTED).len() > 100_000
    });
    assert_eq!(told(&site, "/seen?"), [json!([page, "Home", "undefined"])]);

    // It closes with a click beside it, or with Escape.
    let (x, y) = desk.on_page(500, 600);
    desk.click(x, y);
    wait_until("closed by the click", || is_closed(&desk));
    open();
    wait_until("open again", || desk.pixels(BUTTON).len() > 3_000);
    desk.key("Escape");
    wait_until("closed by the key", || is_closed(&desk));

    // A site opens in a tab, never in it.
    open();
    click_on(&desk, LINK);
    wait_until("the site", || site.count("/left") == 1);
    wait_until("closed by the link", || is_closed(&desk));
    let tabs = || desk.state()["tabs"]["list"].as_array().unwrap().clone();
    assert_eq!(tabs().len(), 2);

    // Its options are in a tab. A site in this page has nothing of the extension.
    desk.run(json!({ "cmd": "open-extension-options", "id": id }));
    click_on(&desk, OPTION);
    wait_until("the page learns it", || {
        told(&site, "/color?").contains(&json!("rgb(1, 2, 3)"))
    });
    assert_eq!(tabs().len(), 3);
    assert_eq!(tabs()[2]["title"], "Options");
    wait_until("the answer to the site", || {
        !told(&site, "/refused?").is_empty()
    });
    assert_eq!(told(&site, "/refused?"), [json!(true)]);

    // Never above a bubble.
    desk.run(json!({ "cmd": "navigate", "input": page }));
    let visits = site.count("/");
    wait_until("the page again", || {
        site.count("/") > visits - 1 && tabs()[2]["title"] == "Home"
    });
    desk.key("ctrl+shift+b");
    wait_until("the bubble", || {
        tabs().iter().any(|tab| tab["bubble"] == true)
    });
    open();
    thread::sleep(Duration::from_secs(2));
    assert!(is_closed(&desk));
    let former = tabs().len();
    desk.run(json!({ "cmd": "open-extension-options", "id": id }));
    wait_until("the options", || {
        tabs()
            .iter()
            .any(|tab| tab["title"] == "Options" && tab["bubble"] == false)
    });
    assert_eq!(tabs().len(), former + 1);
}

#[test]
fn an_extension_is_added_from_a_file_then_turned_off_and_removed() {
    let site = site();
    let mut desk = Desk::start_with(&["--steered"], &json!({}), &site.url("/"));
    wait_until("the first page", || site.count("/") == 1);
    let file = STANDARD.encode(made(FOLLOWING, ""));
    let adding = |desk: &Desk| desk.state()["extension"]["adding"].clone();
    let give = |desk: &Desk| {
        desk.run(json!({ "cmd": "add-extension-file", "file": file }));
        wait_until("the question", || adding(desk)["step"] == "asking");
    };
    // Nothing is written before the answer.
    give(&desk);
    let rights = json!(["tabs", "some-pages", "blocking"]);
    assert_eq!(adding(&desk)["rights"]["list"], rights);
    desk.run(json!({ "cmd": "forget-extension" }));
    assert!(!desk.has("extensions"));
    assert_eq!(desk.state()["extensions"], json!([]));

    give(&desk);
    desk.run(json!({ "cmd": "accept-extension" }));
    wait_until("the extension", || {
        desk.state()["extensions"][0]["name"] == "Made" && adding(&desk).is_null()
    });
    let id = desk.state()["extensions"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let there = || told(&site, "/there?").len();
    let visit = |desk: &Desk| {
        let (visits, seen) = (site.count("/"), there());
        desk.run(json!({ "cmd": "navigate", "input": site.url("/") }));
        wait_until("another visit", || site.count("/") > visits);
        thread::sleep(Duration::from_secs(2));
        there() > seen
    };
    assert!(visit(&desk));
    for is_on in [false, true] {
        desk.run(json!({ "cmd": "turn-extension", "id": id, "isOn": is_on }));
        assert_eq!(visit(&desk), is_on);
    }
    desk.start_again(&site.url("/start"));
    wait_until("the next start", || site.count("/start") == 1);
    assert!(visit(&desk));

    let kept = format!("extensions-kept/{id}.json");
    assert_eq!(
        desk.stored(&kept)["local"]["site"],
        site.url("").trim_end_matches('/')
    );
    desk.run(json!({ "cmd": "remove-extension", "id": id }));
    assert_eq!(desk.state()["extensions"], json!([]));
    assert!(!desk.has(&kept) && !desk.has(&format!("extensions/{id}")));
    assert!(!visit(&desk));
}

/// The orange of the name of Dark Reader, at the top of its small window and of its options.
const NAME: [u8; 3] = [233, 108, 76];

/// Clicks in a page of Dark Reader, at this place from the corner of its name.
fn click_in_dark_reader(desk: &Desk, (x, y): (u32, u32)) {
    let mut corner = None;
    wait_until("the page of Dark Reader", || {
        let name = desk.pixels(NAME);
        // Its icon in the bars has this color too, but no long line of it.
        let row = |line: u32| name.iter().filter(|&&(_, y)| y == line).count();
        let top = name.iter().map(|&(_, y)| y).find(|&y| row(y) > 60);
        corner = top.and_then(|top| {
            let left = name.iter().filter(|&&(_, y)| y >= top).map(|&(x, _)| x);
            Some((left.min()?, top))
        });
        corner.is_some()
    });
    thread::sleep(Duration::from_secs(1));
    let (left, top) = corner.unwrap();
    desk.click(left + x, top + y);
}

#[test]
#[ignore = "needs Dark Reader 4.9.138: BRUME_DARK_READER=<its .zip> cargo test --test linux dark_reader -- --ignored"]
fn dark_reader_is_turned_off_and_on_and_adjusted() {
    const OFF: (u32, u32) = (213, 46);
    const ON: (u32, u32) = (162, 46);
    const LIGHT: (u32, u32) = (161, 152);
    const DARK: (u32, u32) = (78, 152);
    const BRIGHTER: (u32, u32) = (226, 202);

    let file = env::var_os("BRUME_DARK_READER").expect("the file of Dark Reader");
    let white = "<!doctype html><title>White</title><body style='background: #fff'>";
    let site = Site::start(&[("/", Answer::Page(white)), ("/start", Answer::Page(""))]);
    let mut desk = with_extension(&site, &fs::read(file).unwrap(), &site.url("/"));
    let becomes = |desk: &Desk, name: &str, color| {
        wait_until(name, || desk.pixels(color).len() > 100_000);
    };
    becomes(&desk, "dark at the first visit", [24, 26, 27]);
    let extension = desk.state()["extensions"][0].clone();
    assert_eq!(extension["name"], "Dark Reader");
    let id = &extension["id"];

    desk.run(json!({ "cmd": "open-extension", "id": id }));
    click_in_dark_reader(&desk, OFF);
    becomes(&desk, "white when it is off", [255; 3]);
    click_in_dark_reader(&desk, ON);
    becomes(&desk, "dark when it is on", [24, 26, 27]);
    click_in_dark_reader(&desk, LIGHT);
    becomes(&desk, "its light colors", [220, 218, 215]);
    click_in_dark_reader(&desk, DARK);
    becomes(&desk, "its dark colors", [24, 26, 27]);
    for _ in 0..4 {
        click_in_dark_reader(&desk, BRIGHTER);
    }
    becomes(&desk, "brighter", [29, 31, 32]);
    desk.key("Escape");
    wait_until("closed", || desk.state()["extension"]["window"].is_null());

    // What was chosen is still there after a new start, and its options change it too, from a tab.
    desk.start_again(&site.url("/"));
    becomes(&desk, "as bright as before", [29, 31, 32]);
    desk.run(json!({ "cmd": "open-extension-options", "id": id }));
    click_in_dark_reader(&desk, OFF);
    thread::sleep(Duration::from_secs(1));
    let options = desk.state()["tabs"]["list"][1].clone();
    assert_eq!(options["title"], "Dark Reader settings");
    desk.run(json!({ "cmd": "close-tab", "id": options["id"] }));
    becomes(&desk, "white again", [255; 3]);
}
