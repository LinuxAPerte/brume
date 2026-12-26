//! What the user types in the interface, while the pages do something else.

use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_A, VK_CONTROL, VK_E, VK_ESCAPE, VK_K, VK_L, VK_S, VK_T,
};

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{Answer::*, Site},
};

/// Tells whether this field of the interface has the keyboard.
fn has_keyboard(field: &str) -> String {
    format!("document.hasFocus() && document.activeElement.id === '{field}'")
}

/// Checks that a field has the keyboard. For the drawn bars, only a key can tell it: this one stays in the field.
#[track_caller]
fn wait_for_field(browser: &Browser, field: &str) {
    if browser.is_native() {
        browser.type_in_bars("a", "a");
    } else {
        browser.until(&has_keyboard(field));
    }
}

fn type_address(browser: &Browser) {
    browser.run("focus-address");
    browser.until(&has_keyboard("address-field"));
    browser.interface().type_text("exam");
    browser.until("document.querySelector('.address .results')");
}

#[test]
fn a_page_that_arrives_leaves_the_keyboard() {
    const WITH_FIELD: &str = "<title>H</title><input autofocus>";
    let site = Site::start(&[
        ("/a", Page("<title>A</title>")),
        ("/held", HeldPage(WITH_FIELD)),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    page.until("document.hasFocus()");

    browser.send("navigate", json!({ "input": site.url("/held") }));
    browser.run("focus-address");
    wait_for_field(&browser, "address-field");
    site.mend(true);
    let page = browser.loaded(&site.url("/held"));
    if browser.is_native() {
        browser.type_in_bars("b", "ab");
        assert_eq!(page.eval("document.querySelector('input').value"), "");
        // The first one gives the address back. What is written would keep the keyboard.
        browser.press(&[], VK_ESCAPE, "true");
        browser.press(&[], VK_ESCAPE, "true");
    } else {
        browser.send("focus-page", json!({}));
    }
    page.until("document.hasFocus()");
    site.mend(false);

    // The first screen has the keyboard in its own field, which goes away with it.
    browser.run("new-tab");
    wait_for_field(&browser, "search-field");
    let page = browser.open(&site.url("/a"));
    page.until("document.hasFocus()");
    browser.close();
}

#[test]
fn a_page_cannot_interrupt_what_is_typed() {
    const ASKING: &str = "<title>Q</title><button onclick=\"setTimeout(
        () => { document.title = 'answer ' + confirm('Sure?') }, 300)\">x</button>";
    let site = Site::start(&[("/q", Page(ASKING))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/q"));
    if browser.is_native() {
        page.click("button");
        browser.run("focus-address");
        browser.type_in_bars("exam", "exam");
        browser.until("S.question");
        assert!(!browser.has_part("Question"));
        browser.type_in_bars("ple", "example");
        // The address of the page comes back first, and the question after it.
        browser.press(&[], VK_ESCAPE, "S.question");
        browser.press(&[], VK_ESCAPE, "S.question");
        wait_until("the question", || browser.has_part("Question"));
        browser.send(
            "answer-dialog",
            json!({ "accept": false, "text": "", "silence": false }),
        );
        browser.until("S.page.title === 'answer false'");
        return browser.close();
    }
    let question = "document.querySelector('.prompt')";

    page.click("button");
    type_address(&browser);
    browser.until("S.question");
    assert_eq!(browser.get(&format!("Boolean({question})")), false);
    let field = "document.getElementById('address-field').value";
    assert_eq!(browser.get(field), "exam");
    assert_eq!(browser.get(&has_keyboard("address-field")), true);

    // The question comes after the text, and does not take the keyboard at once.
    let escape = json!({ "type": "keyDown", "key": "Escape", "code": "Escape" });
    browser
        .interface()
        .call("Input.dispatchKeyEvent", escape.clone());
    browser.until(question);
    assert_eq!(browser.get(&has_keyboard("address-field")), true);
    browser.interface().call("Input.dispatchKeyEvent", escape);
    browser.until(&format!("{question}.contains(document.activeElement)"));
    browser.send(
        "answer-dialog",
        json!({ "accept": false, "text": "", "silence": false }),
    );
    browser.until("S.page.title === 'answer false'");
    browser.close();
}

/// The page knows when the user starts to type: the window that it opens then, or the page behind it, must read nothing.
#[test]
fn another_tab_never_reads_what_is_typed() {
    const OPENER: &str =
        "<title>O</title><button onclick=\"window.open('/closing' + location.search)\">x</button>
        <script>onkeydown = event => fetch('/heard?' + event.key)</script>";
    const CLOSING: &str =
        "<title>C</title><button onclick=\"setTimeout(() => window.open('/window'), 1000)\">x</button>
        <i onclick=\"setTimeout(() => window.close(), 1000)\">x</i>";
    const WINDOW: &str =
        "<title>W</title><script>onkeydown = event => fetch('/heard?' + event.key)</script>";
    let site = Site::start(&[
        ("/opener", Page(OPENER)),
        ("/closing", Page(CLOSING)),
        ("/window", Page(WINDOW)),
        ("/heard", Page("")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    // The pages of the first time are still open: the second time has its own addresses.
    for (what, address) in [("button", "/window"), ("i", "/opener?i")] {
        let opener = site.url(&format!("/opener?{what}"));
        browser.open(&opener).click("button");
        let page = browser.loaded(&site.url(&format!("/closing?{what}")));
        page.click(what);
        let is_there = format!("S.page.url === '{}'", site.url(address));
        if browser.is_native() {
            browser.run("focus-address");
            browser.type_in_bars("ex", "ex");
            browser.until(&is_there);
            browser.type_in_bars("am", "exam");
        } else {
            type_address(&browser);
            browser.until(&is_there);
            browser.until(&has_keyboard("address-field"));
        }
        for letter in ["e", "x", "a", "m"] {
            let heard = format!("/heard?{letter}");
            assert_eq!(site.count(&heard), 0, "{address}: {letter}");
        }
        browser.send("focus-page", json!({}));
    }
    browser.close();
}

/// The tab behind would otherwise receive what is typed next: two pages of the same site can agree on it.
#[test]
fn a_tab_that_closes_itself_does_not_give_what_is_typed_to_the_one_behind() {
    const ACCOMPLICE: &str = "<title>A</title><button onclick=\"window.open('/leaver')\">x</button>
        <script>const keys = []; onkeydown = (event) => keys.push(event.key)</script>";
    const LEAVER: &str = "<title>L</title><script>onblur = () => setTimeout(close, 700)</script>";
    let site = Site::start(&[("/a", Page(ACCOMPLICE)), ("/leaver", Page(LEAVER))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let accomplice = browser.open(&site.url("/a"));
    accomplice.click("button");
    let leaver = browser.loaded(&site.url("/leaver"));
    leaver.until("document.hasFocus()");

    // Nothing is typed yet when the tab closes.
    if browser.is_native() {
        browser.hold(&[VK_CONTROL], VK_L, || {
            wait_until("the end of the tab", || {
                browser.get("S.tabs.list.length") == 1
            });
        });
        browser.type_in_bars("a", "a");
    } else {
        browser.press(&[VK_CONTROL], VK_L, &has_keyboard("address-field"));
        browser.until("S.tabs.list.length === 1");
        browser.press(&[], VK_A, "document.activeElement.value === 'a'");
    }
    assert_eq!(accomplice.eval("keys.includes('a')"), false);
    browser.close();
}

#[test]
fn a_tab_behind_does_not_disturb_the_active_one() {
    const OPENER: &str = "<title>O</title><button onclick=\"window.open('/window')\">x</button>";
    let site = Site::start(&[
        ("/opener", Page(OPENER)),
        ("/window", Page("<title>W</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let opener = site.url("/opener");
    browser.open(&opener).click("button");
    let window = browser.loaded(&site.url("/window"));
    let first = browser.get("S.tabs.list[0].id");
    browser.send("select-tab", json!({ "id": first }));
    browser.loaded(&opener);
    browser.run("find");
    if browser.is_native() {
        wait_until("the search", || browser.has_part("Find"));
        assert_eq!(browser.get("S.page.found"), json!(null));
    } else {
        browser.until(&has_keyboard("find-field"));
    }

    window.eval("setTimeout(close) && 0");
    browser.until("S.tabs.list.length === 1");
    assert_eq!(browser.get("S.page.title"), "O");
    if browser.is_native() {
        // The letter of the button of the page.
        browser.type_keys("x");
        browser.until("S.page.found");
    } else {
        assert_eq!(browser.get(&has_keyboard("find-field")), true);
    }
    browser.close();
}

/// The palette once opened without the keyboard under Linux: the keys have to be real ones.
#[test]
fn the_palette_takes_the_keys_that_the_page_had() {
    // A letter that goes to the page is in the title, which a failure prints.
    const LISTENING: &str =
        "<title>A</title><input autofocus oninput=\"document.title = 'the page got ' + value\">";
    let site = Site::start(&[("/a", Page(LISTENING))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    page.until("document.hasFocus()");
    if browser.is_native() {
        let is_open = || browser.has_part("PaletteFrame");
        browser.hold(&[VK_CONTROL], VK_K, || wait_until("the palette", is_open));
        browser.type_keys("set");
        // The last line repeats what is typed.
        wait_until("what is typed", || {
            let lines = browser.names_of("Result");
            lines.last().is_some_and(|line| line.starts_with("set, "))
        });
        browser.hold(&[], VK_ESCAPE, || {
            wait_until("the end of the palette", || !is_open());
        });
        assert!(!browser.has_page_of_the_interface());
    } else {
        browser.press(
            &[VK_CONTROL],
            VK_K,
            "document.hasFocus() && document.activeElement.closest('.palette')",
        );
        for (key, text) in [(VK_S, "s"), (VK_E, "se"), (VK_T, "set")] {
            browser.press(&[], key, &format!("V.panel?.text === '{text}'"));
        }
        browser.press(&[], VK_ESCAPE, "!document.querySelector('.palette')");
    }
    page.until("document.hasFocus()");
    assert_eq!(page.eval("document.querySelector('input').value"), "");
    browser.close();
}
