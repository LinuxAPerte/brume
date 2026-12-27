//! What becomes of a pinned tab when its bookmark leaves, when its site is hidden, and when others move around it.

use std::{thread, time::Duration};

use serde_json::{Value, json};

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{Answer, Site},
};

const PAGE: Answer = Answer::Page("<title>Lamp</title><p>lamp</p>");

fn site() -> Site {
    Site::start(&[
        ("/a", PAGE),
        ("/b", PAGE),
        ("/c", PAGE),
        ("/d", PAGE),
        ("/e", PAGE),
    ])
}

fn simple(more: Value) -> Value {
    let mut settings = json!({ "style": "simple", "language": "english" });
    settings
        .as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    settings
}

fn tab(browser: &Browser, path: &str) -> Value {
    browser.get(&format!(
        "S.tabs.list.find((tab) => tab.url.endsWith('{path}')).id"
    ))
}

fn order(browser: &Browser) -> Value {
    browser.get("S.tabs.list.map((tab) => tab.url.split('/').at(-1)).join('')")
}

fn pin(browser: &Browser, path: &str) {
    browser.send(
        "group",
        json!({ "action": "pin", "tab": tab(browser, path) }),
    );
}

#[test]
fn a_tab_whose_bookmark_leaves_comes_back_in_the_column() {
    let site = site();
    let profile = Profile::new("", simple(json!({})));
    let browser = profile.start();
    browser.open(&site.url("/a"));
    browser.open_tab(&site.url("/b"));
    pin(&browser, "/a");
    browser.until("S.tabs.pins.length === 1");
    let bookmark = browser.get("S.tabs.pins[0].id");
    browser.send("remove-bookmark", json!({ "id": bookmark }));
    let interface = browser.interface();
    interface.until("!document.querySelector('.pin') && document.querySelectorAll('.sidebar [data-tab]').length === 2");

    // The next site has its own tile, which leads to its own tab.
    pin(&browser, "/b");
    interface.until("document.querySelector('.pin')");
    interface.click(".pin");
    browser.until("S.page?.url?.endsWith('/b')");
    assert_eq!(
        browser.get("S.tabs.list.filter((tab) => tab.pin !== null).length"),
        1
    );
    browser.close();
}

#[test]
fn a_hidden_site_has_no_name_in_the_column() {
    let site = site();
    let hidden = site.url("/a").replace("127.0.0.1", "localhost");
    let profile = Profile::new("", simple(json!({})));
    let browser = profile.start();
    browser.open(&hidden);
    browser.open_tab(&site.url("/b"));
    browser.open_tab(&site.url("/c"));
    pin(&browser, "/a");
    let command = json!({ "action": "new", "tab": tab(&browser, "/b"), "name": "localhost" });
    browser.send("group", command);
    browser.until("S.tabs.groups[0]?.name === 'localhost' && S.tabs.pins[0].title === 'Lamp'");
    let change = json!({ "site": "localhost", "list": "veiled", "included": true });
    browser.send("set-site", change);
    browser.until("S.tabs.groups[0].name === '' && S.tabs.pins[0].title === '' && S.tabs.pins[0].icon === null");
    let interface = browser.interface();
    interface.until("document.querySelector('.pin').title === 'Hidden page'");
    // Under the veil of the window, only the user sees them.
    browser.run("veil");
    browser.until("S.tabs.groups[0].name === 'localhost' && S.tabs.pins[0].title === 'Lamp'");
    browser.close();
}

#[test]
fn a_tab_at_the_top_goes_where_the_mouse_takes_it() {
    let site = site();
    let profile = Profile::new("", simple(json!({ "tabLayout": "horizontal" })));
    let browser = profile.start();
    browser.open(&site.url("/a"));
    for path in ["/b", "/c", "/d", "/e"] {
        browser.open_tab(&site.url(path));
    }
    pin(&browser, "/a");
    pin(&browser, "/b");
    browser.until("S.tabs.pins.length === 2");
    assert_eq!(order(&browser), "abcde");
    let drag = |from: Value, to: Value| {
        browser.interface().eval(&format!(
            "(() => {{
                const row = (id) => document.querySelector(`[data-tab='${{id}}']`);
                const [from, to] = [row({from}), row({to})];
                const middle = (one) => one.getBoundingClientRect().left + one.offsetWidth / 2;
                from.setPointerCapture = () => {{}};
                const event = (type, x) => from.dispatchEvent(new PointerEvent(type,
                    {{ bubbles: true, button: 0, buttons: 1, pointerId: 1, clientX: x, clientY: 20 }}));
                const [start, end] = [middle(from), middle(to)];
                event('pointerdown', start);
                event('pointermove', end + Math.sign(end - start) * 3);
                event('pointerup', end);
            }})()"
        ));
    };
    drag(tab(&browser, "/d"), tab(&browser, "/c"));
    browser.until("S.tabs.list.map((tab) => tab.url.split('/').at(-1)).join('') === 'abdce'");
    drag(tab(&browser, "/d"), tab(&browser, "/e"));
    browser.until("S.tabs.list.map((tab) => tab.url.split('/').at(-1)).join('') === 'abced'");
    browser.close();
}

/// Some sites have an icon for the day and another one for the night: the one of a pinned site must follow. An icon that
/// counts messages must not stay on the disk.
#[test]
fn the_icon_of_a_pinned_site_follows_the_one_of_its_page() {
    const DRAWN: &str = "<title>Lamp</title><link id=icon rel=icon><script>
        function paint(color) {
            const image = document.createElement('canvas');
            image.width = image.height = 32;
            const pen = image.getContext('2d');
            pen.fillStyle = color;
            pen.fillRect(0, 0, 32, 32);
            document.getElementById('icon').href = image.toDataURL();
        }
        paint(sessionStorage.seen ? '#0000ff' : '#ff0000');
        sessionStorage.seen = 1;
        matchMedia('(prefers-color-scheme: dark)').onchange = () => paint('#ff00ff');
    </script>";
    let site = Site::start(&[("/a", Answer::Page(DRAWN))]);
    let profile = Profile::new("", simple(json!({ "theme": "light" })));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    browser.until("S.tabs.list.find((tab) => tab.url.endsWith('/a')).icon");
    pin(&browser, "/a");
    browser.until("S.tabs.pins[0]?.icon");
    browser.run("new-tab");
    let interface = browser.interface();
    let shows = |red: u8, blue: u8| {
        interface.until(&format!(
            "(() => {{
                const image = document.querySelector('.favourites img');
                if (!image?.complete || !image.naturalWidth) return false;
                const canvas = document.createElement('canvas');
                canvas.width = canvas.height = 1;
                const pen = canvas.getContext('2d');
                pen.drawImage(image, 0, 0, 1, 1);
                const [red, , blue] = pen.getImageData(0, 0, 1, 1).data;
                return red === {red} && blue === {blue};
            }})()"
        ));
    };
    shows(255, 0);

    // Long after its arrival, the page only changes its own tab.
    thread::sleep(Duration::from_millis(5200));
    let icon = || browser.get("S.tabs.list.find((tab) => tab.url.endsWith('/a')).icon");
    let counts_messages = || {
        let (before, kept) = (icon(), browser.get("S.tabs.pins[0].icon"));
        page.eval("paint('#00ff00'); 0");
        wait_until("the icon of the tab", || icon() != before);
        assert_eq!(browser.get("S.tabs.pins[0].icon"), kept);
    };
    counts_messages();
    shows(255, 0);

    // The page only knows the new theme once it is shown.
    let select = |tab: Value| browser.send("select-tab", json!({ "id": tab }));
    let (own, blank) = (
        browser.get("S.tabs.list.find((tab) => tab.url.endsWith('/a')).id"),
        browser.get("S.tabs.active"),
    );
    browser.set("theme", json!("dark"));
    let before = icon();
    select(own);
    wait_until("the icon of the night", || icon() != before);
    counts_messages();
    select(blank);
    shows(255, 255);

    page.eval("location.reload(); 0");
    shows(0, 255);
    browser.close();
}
