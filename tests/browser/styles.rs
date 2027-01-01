//! The two styles: changing from one to the other, the groups of tabs, the pinned sites and the settings.

use std::{fs, thread, time::Duration};

use serde_json::{Value, json};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_A;

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{Answer, Site},
    settings_pages::in_each_style,
};

const PAGE: Answer = Answer::Page("<title>Lamp</title><p>lamp</p>");

fn site() -> Site {
    Site::start(&[("/a", PAGE), ("/b", PAGE), ("/c", PAGE), ("/d", PAGE)])
}

fn simple(more: Value) -> Value {
    let mut settings = json!({ "style": "simple" });
    let more = more.as_object().unwrap().clone();
    settings.as_object_mut().unwrap().extend(more);
    settings
}

fn tab(browser: &Browser, path: &str) -> Value {
    browser.get(&format!(
        "S.tabs.list.find((tab) => tab.url.endsWith('{path}')).id"
    ))
}

/// The paths of the tabs, in the order of the list.
fn order(browser: &Browser) -> Value {
    browser.get("S.tabs.list.map((tab) => tab.url.split('/').at(-1))")
}

fn group(browser: &Browser, command: Value) {
    browser.send("group", command);
}

fn open_all(browser: &Browser, site: &Site) {
    browser.open(&site.url("/a"));
    for path in ["/b", "/c", "/d"] {
        browser.open_tab(&site.url(path));
    }
}

#[test]
fn the_style_changes_under_an_open_page() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--style", "pixel"]);
    let page = browser.open(&site.url("/a"));
    page.eval("window.kept = 1; 0");
    let interface = browser.interface();
    let shown = "document.documentElement.dataset.style";
    // The same column has the drawings, the corners and the letters of its style.
    let dressed = "(() => { const column = document.querySelector('.finder');
        const { cornerShape, fontFamily } = getComputedStyle(column.querySelector('.find-tab'));
        return [column.querySelector('use').getAttribute('href').split('-')[0], cornerShape, fontFamily.split(',')[0]].join(); })()";
    let in_cells = "'#cell,superellipse(-infinity),\"Atkinson Hyperlegible Next\"'";
    let in_simple = "'#icon,superellipse(1),\"Segoe UI Variable Text\"'";
    // A former version only had this one.
    assert_eq!(interface.eval(shown), "cells");
    interface.until(&format!("{dressed} === {in_cells}"));

    let seen = "[matchMedia('(prefers-color-scheme: dark)').matches, matchMedia('(forced-colors: active)').matches,
        getComputedStyle(document.body).font, (() => { const one = document.createElement('i'); one.style.color = 'AccentColor';
        document.body.append(one); return getComputedStyle(one).color; })()]";
    let before = page.eval(seen);
    browser.set("style", json!("simple"));
    interface.until(&format!(
        "{shown} === 'simple' && {dressed} === {in_simple}"
    ));
    // The colour on screen is a shade of the chosen one, which can always be read.
    let lamp = "getComputedStyle(document.documentElement).getPropertyValue('--lamp-fill')";
    let first = interface.eval(lamp);
    browser.set("accent", json!("#e0357f"));
    interface.until(&format!("{lamp} !== {first}"));
    assert_eq!(page.eval("window.kept"), 1);
    assert_eq!(page.eval(seen), before);
    assert_eq!(browser.get("S.settings.styles"), json!(["simple", "cells"]));

    browser.set("accent", json!("red;}"));
    assert_eq!(browser.get("S.settings.accent"), "#e0357f");
    browser.set("style", json!("cells"));
    interface.until(&format!("{shown} === 'cells' && {dressed} === {in_cells}"));
    assert_eq!(page.eval("window.kept"), 1);
    browser.close();
}

#[test]
fn groups_hold_their_tabs_together() {
    let site = site();
    let browser_profile = Profile::new("", simple(json!({})));
    let browser = browser_profile.start();
    open_all(&browser, &site);
    group(
        &browser,
        json!({ "action": "new", "tab": tab(&browser, "/c"), "name": "  Week-end  " }),
    );
    browser.until("S.tabs.groups.length === 1");
    let id = browser.get("S.tabs.groups[0].id");
    assert_eq!(browser.get("S.tabs.groups[0].name"), "Week-end");
    group(
        &browser,
        json!({ "action": "move", "tab": tab(&browser, "/a"), "group": id }),
    );
    browser.until("S.tabs.list.filter((tab) => tab.group !== null).length === 2");
    // The groups come first, whatever the order of the opening.
    assert_eq!(order(&browser), json!(["c", "a", "b", "d"]));
    let interface = browser.interface();
    let shown = "[...document.querySelectorAll('.tab-group .tab')].length";
    interface.until(&format!("{shown} === 2"));

    interface.click(".group-head");
    browser.until("S.tabs.groups[0].isFolded");
    interface.until(&format!("{shown} === 0"));
    group(
        &browser,
        json!({ "action": "edit", "id": id, "name": "Mer", "colour": 2 }),
    );
    browser.until("S.tabs.groups[0].name === 'Mer' && S.tabs.groups[0].colour === 2");
    // The other tabs of the group close, never the ones out of it.
    group(
        &browser,
        json!({ "action": "close", "id": id, "except": tab(&browser, "/a") }),
    );
    browser.until("S.tabs.list.length === 3");
    assert_eq!(order(&browser), json!(["a", "b", "d"]));
    group(&browser, json!({ "action": "undo", "id": id }));
    browser.until("S.tabs.groups.length === 0 && S.tabs.list.length === 3");
    browser.close();
}

#[test]
fn a_pinned_site_stays_and_its_tab_does_not() {
    let site = site();
    let profile = Profile::new("", simple(json!({})));
    let browser = profile.start();
    open_all(&browser, &site);
    group(
        &browser,
        json!({ "action": "pin", "tab": tab(&browser, "/b") }),
    );
    browser.until("S.tabs.pins.length === 1");
    // It is a bookmark like the others.
    assert_eq!(browser.get("S.bookmarks.length"), 1);
    assert_eq!(order(&browser), json!(["b", "a", "c", "d"]));
    browser.close();

    let browser = profile.start();
    browser.until("S.tabs.pins.length === 1");
    assert_eq!(
        browser.get("S.tabs.list.filter((tab) => tab.url).length"),
        0
    );
    let interface = browser.interface();
    interface.until("document.querySelector('.pin')");
    interface.click(".pin");
    browser.until("S.page?.url?.endsWith('/b')");
    // The same press goes to the tab that is open.
    interface.click(".pin");
    assert_eq!(
        browser.get("S.tabs.list.filter((tab) => tab.url.endsWith('/b')).length"),
        1
    );
    let id = browser.get("S.tabs.pins[0].id");
    group(&browser, json!({ "action": "unpin", "id": id }));
    browser.until("S.tabs.pins.length === 0");
    assert_eq!(browser.get("S.bookmarks.length"), 1);
    browser.close();
}

#[test]
fn groups_are_forgotten_unless_the_user_keeps_them() {
    let site = site();
    let profile = Profile::new("", simple(json!({})));
    let file = profile.data().join("groups.bin");
    for keeps in [false, true] {
        let browser = profile.start();
        browser.set("keepGroups", json!(keeps));
        open_all(&browser, &site);
        group(
            &browser,
            json!({ "action": "new", "tab": tab(&browser, "/c"), "name": "Phare" }),
        );
        browser.until("S.tabs.groups.length === 1");
        let id = browser.get("S.tabs.groups[0].id");
        group(
            &browser,
            json!({ "action": "move", "tab": tab(&browser, "/a"), "group": id }),
        );
        browser.until("S.tabs.list.filter((tab) => tab.group !== null).length === 2");
        browser.close();
        assert_eq!(file.exists(), keeps);
    }
    let written = fs::read(&file).unwrap();
    for clear in ["Phare", "127.0.0.1", "http", "Lamp"] {
        let found = written
            .windows(clear.len())
            .any(|part| part == clear.as_bytes());
        assert!(!found, "{clear} is readable in the file");
    }

    // A window that closes before anything is read loses nothing, nor does a file that cannot be read.
    for delay in [0, 50, 400] {
        profile.start_and_close(Duration::from_millis(delay));
    }
    let damaged = [&written[..], b"more"].concat();
    fs::write(&file, &damaged).unwrap();
    let browser = profile.start();
    browser.until("S.tabs.kept.length === 0 && S.vault");
    browser.close();
    assert_eq!(fs::read(&file).unwrap(), damaged);
    fs::write(&file, &written).unwrap();

    let browser = profile.start();
    browser.until("S.tabs.kept.length === 1");
    // Nothing opens by itself.
    assert_eq!(browser.get("S.tabs.groups.length"), 0);
    let interface = browser.interface();
    interface.until("document.querySelector('.is-kept button')");
    interface.click(".is-kept button");
    browser.until("S.tabs.groups.length === 1 && S.tabs.kept.length === 0");
    browser.until("S.page?.url?.endsWith('/c') && S.page.painted");
    assert_eq!(
        browser.get("S.tabs.list.filter((tab) => tab.group !== null).map((tab) => [tab.url.split('/').at(-1), tab.sleep])"),
        json!([["c", "awake"], ["a", "closed"]])
    );
    browser.set("keepGroups", json!(false));
    wait_until("the file goes away", || !file.exists());
    browser.close();
    assert!(!file.exists());
}

#[test]
fn a_tab_sleeps_when_the_user_asks() {
    let site = site();
    let profile = Profile::new("", simple(json!({ "memorySaver": "off" })));
    let browser = profile.start();
    open_all(&browser, &site);
    let sleeper = tab(&browser, "/a");
    group(&browser, json!({ "action": "sleep", "tab": sleeper }));
    browser.until("S.tabs.list.find((tab) => tab.url.endsWith('/a')).sleep === 'closed'");
    browser.send("select-tab", json!({ "id": sleeper }));
    browser.until("S.page.url.endsWith('/a') && S.page.painted");
    browser.close();
}

#[test]
fn a_page_already_open_is_shown_on_request() {
    let site = site();
    let profile = Profile::new("", simple(json!({ "language": "english" })));
    let browser = profile.start();
    open_all(&browser, &site);
    let interface = browser.interface();
    assert!(interface.eval("document.querySelector('.toast')").is_null());
    // A new address is nowhere else, even when its tab opens behind.
    let behind = json!({ "input": site.url("/a?new"), "newTab": true, "background": true });
    browser.send("navigate", behind);
    browser.until("S.tabs.list.length === 5");
    assert!(interface.eval("document.querySelector('.toast')").is_null());
    // The page opens as the user asked.
    let first = tab(&browser, "/a");
    browser.send(
        "navigate",
        json!({ "input": site.url("/a"), "newTab": true }),
    );
    interface.until("document.querySelector('.toast .button')?.innerText === 'Go there'");
    assert_eq!(browser.get("S.tabs.list.length"), 6);
    assert_ne!(browser.get("S.tabs.active"), first);
    // The message goes above the page once there is one.
    interface.until("document.querySelector('.toast.is-docked')");
    interface.click(".toast .button");
    browser.until(&format!("S.tabs.active === {first}"));
    browser.close();
}

#[test]
fn a_message_that_leaves_gives_its_room_back_to_the_page() {
    let site = site();
    let profile = Profile::new("", simple(json!({})));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    let height = page.eval("innerHeight");
    // The second one is already open, and the message comes. The third one loads while it is there.
    for address in ["/b", "/b", "/c"] {
        let behind = json!({ "input": site.url(address), "newTab": true, "background": true });
        browser.send("navigate", behind);
    }
    let interface = browser.interface();
    interface.until("document.querySelector('.toast.is-docked')");
    page.until(&format!("innerHeight < {height}"));
    interface.click(".toast > :last-child");
    page.until(&format!("innerHeight === {height}"));
    // A page behind has the right size as soon as it is chosen.
    let last = browser.get("S.tabs.list.at(-1).id");
    browser.send("select-tab", json!({ "id": last }));
    let behind = "document.visibilityState === 'visible' && innerHeight";
    browser
        .page(&site.url("/c"))
        .until(&format!("{behind} === {height}"));
    browser.close();
}

const TYPING: Answer = Answer::Page("<title>Typing</title><textarea autofocus></textarea>");

/// The mouse can rest on the column while the user types: what opens there never takes a letter.
#[test]
fn what_opens_under_the_mouse_leaves_the_keyboard_to_the_page() {
    let site = Site::start(&[("/a", PAGE), ("/b", PAGE), ("/typing", TYPING)]);
    for is_narrow in [false, true] {
        let profile = Profile::new("", simple(json!({ "sidebarCollapsed": is_narrow })));
        let browser = profile.start();
        browser.open(&site.url("/a"));
        browser.open_tab(&site.url("/b"));
        group(
            &browser,
            json!({ "action": "new", "tab": tab(&browser, "/b"), "name": "Mer" }),
        );
        browser.until("S.tabs.groups.length === 1");
        let page = browser.open_tab(&site.url("/typing"));
        page.click("textarea");
        page.until("document.hasFocus()");
        let interface = browser.interface();
        let (under, card) = if is_narrow {
            (".group-head", ".group-card")
        } else {
            ("[role=tab]:not(.is-active)", ".tab-look")
        };
        let mouse = |kind: &str| {
            interface.eval(&format!(
                "(() => {{ const one = document.querySelector('{under}'); const event = new PointerEvent('pointer{kind}');
                    Object.defineProperty(event, 'currentTarget', {{ value: one }}); one['onpointer{kind}'](event); }})(); 0"
            ));
        };
        let typed = browser.type_during(VK_A, || {
            mouse("enter");
            interface.until(&format!("document.querySelector('{card}')"));
            thread::sleep(Duration::from_millis(300));
            mouse("leave");
            interface.until(&format!("!document.querySelector('{card}')"));
            thread::sleep(Duration::from_millis(300));
        });
        assert!(typed > 5, "{typed}");
        page.until(&format!(
            "document.querySelector('textarea').value.length === {typed}"
        ));
        // The field of the address is left while the card is there: the keyboard goes back to the page.
        browser.run("focus-address");
        interface.until("document.activeElement.closest('.address')");
        mouse("enter");
        interface.until(&format!("document.querySelector('{card}')"));
        interface.eval("document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); 0");
        mouse("leave");
        interface.until(&format!("!document.querySelector('{card}')"));
        page.until("document.hasFocus()");
        // A shortcut takes the keyboard even while the card is there.
        mouse("enter");
        interface.until(&format!("document.querySelector('{card}')"));
        browser.run("palette");
        interface.until("document.hasFocus() && document.activeElement.closest('.palette')");
        browser.close_with_a_text();
    }
}

#[test]
fn the_new_tab_shows_the_image_of_the_user() {
    let profile = Profile::new("", simple(json!({})));
    let art = concat!(env!("CARGO_MANIFEST_DIR"), "/ui/art/logo.png");
    fs::copy(art, profile.data().join("new-tab")).unwrap();
    let browser = profile.start();
    let interface = browser.interface();
    interface.until("document.querySelector('.new-tab-image')?.naturalWidth > 0");
    assert!(interface.eval("document.querySelector('.coast')").is_null());
    browser.post("remove-backdrop", json!({}));
    interface
        .until("document.querySelector('.coast') && !document.querySelector('.new-tab-image')");
    assert!(!profile.data().join("new-tab").exists());
    browser.close();
}

/// Behind a card in the middle, the page goes dark. The tabs and the bar stay clear.
#[test]
fn a_card_in_the_middle_darkens_the_page_and_nothing_else() {
    const DARK: &str = "(() => { const dim = document.querySelector('.backdrop.is-dim');
        const { left, top } = dim.getBoundingClientRect();
        const dark = getComputedStyle(dim, '::before');
        const [x, y, width, height] = [dark.left, dark.top, dark.width, dark.height].map(parseFloat);
        return [left + x, top + y, width, height].map(Math.round); })()";
    const PAGE_PLACE: &str = "(() => { const { left, top, width, height } = document.querySelector('#content').getBoundingClientRect();
        return [left, top, width, height].map(Math.round); })()";
    let site = Site::start(&[(
        "/a",
        Answer::Page(
            "<title>Lamp</title><button onclick=\"setTimeout(() => prompt('Name?'))\">ask</button>",
        ),
    )]);
    for settings in in_each_style(json!({})) {
        let profile = Profile::new("", settings);
        let browser = profile.start();
        let page = browser.open(&site.url("/a"));
        let interface = browser.interface();
        let leave = || {
            interface.eval("document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); 0");
        };
        browser.run("palette");
        interface.until("document.querySelector('.palette')");
        assert_eq!(interface.eval(DARK), interface.eval(PAGE_PLACE));
        leave();
        interface.until("!document.querySelector('.palette')");
        // A panel that comes from a button darkens nothing.
        interface.click("#site-button");
        interface.until("document.querySelector('.site-panel')");
        assert!(
            interface
                .eval("document.querySelector('.is-dim')")
                .is_null()
        );
        leave();
        interface.until("!document.querySelector('.site-panel')");
        // The question of a page only holds the page, and has the same dark one behind it.
        page.click("button");
        interface.until("document.querySelector('.prompt')");
        assert_eq!(interface.eval(DARK), interface.eval(PAGE_PLACE));
        interface.click(".prompt .form-actions .button");
        browser.until("!S.question");
        browser.close();
    }
}

/// Side by side, the chosen one has the colour of the main button, and its mark fills its place.
#[test]
fn the_chosen_one_of_two_choices_has_the_colour_of_the_main_button() {
    const CHOSEN: &str = "(() => { const label = document.querySelector('.capture-card .choice .is-chosen');
        const mark = getComputedStyle(label.parentElement, '::before');
        return [mark.backgroundColor, getComputedStyle(label).color, Math.abs(parseFloat(mark.width) - label.offsetWidth) < 1,
            mark.borderTopLeftRadius === getComputedStyle(label.parentElement).borderTopLeftRadius]; })()";
    const MAIN: &str = "(() => { const { backgroundColor, color } = getComputedStyle(document.querySelector('.capture-card .is-primary'));
        return [backgroundColor, color, true, true]; })()";
    let site = site();
    for settings in in_each_style(json!({})) {
        let profile = Profile::new("", settings);
        let browser = profile.start();
        browser.open(&site.url("/a"));
        browser.run("capture");
        let interface = browser.interface();
        interface.until("document.querySelector('.capture-card .is-primary:not(:disabled)')");
        for one in ["first", "last"] {
            interface.click(&format!(".capture-card .choice label:{one}-child"));
            interface.until(&format!(
                "document.querySelector('.capture-card .choice label:{one}-child.is-chosen')"
            ));
            interface.until(&format!(
                "JSON.stringify({CHOSEN}) === JSON.stringify({MAIN})"
            ));
        }
        browser.close();
    }
}
