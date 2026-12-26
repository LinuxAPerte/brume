//! Notice shown when something fills the screen.

use std::time::{Duration, Instant};

use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_A, VK_CONTROL, VK_ESCAPE, VK_F, VK_F11, VK_K, VK_L, VK_RETURN,
};

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{Answer::*, Site},
};

/// A red film. Its size does not depend on the one of the window.
const FILM: &str = "<title>Film</title><body style='margin:0;background:white'>
    <div id=film style='width:200px;height:200px;background:red'></div>
    <button id=full>full</button>
    <script>
    let clicks = 0;
    film.onclick = () => clicks++;
    full.onclick = () => film.requestFullscreen();
    </script>";
const RED: [u8; 3] = [255, 0, 0];

const TEXT: &str = "document.querySelector('.fullscreen-notice')?.innerText";
const BY_USER: &str = "Press F11 to leave full screen";

/// Fills the screen when it loses the keyboard, and keeps what it receives.
const THIEF: &str = "<title>Thief</title><body><button id=start>start</button><script>
    let keys = '', asked = 0, entered = 0, refused = '';
    onkeydown = (event) => { keys += event.key };
    const fill = () => {
      asked++;
      document.body.requestFullscreen().then(() => entered++, (error) => { refused = String(error) });
    };
    onblur = () => setInterval(fill, 100);
    </script>";

/// What the notice says, when there is one.
fn notice(browser: &Browser) -> Option<String> {
    if browser.is_native() {
        let notice = browser.part("Fullscreen")?;
        return notice["name"].as_str().map(str::to_owned);
    }
    browser.get(TEXT).as_str().map(str::to_owned)
}

/// Waits for the notice that names the site of the test.
#[track_caller]
fn wait_for_name(browser: &Browser) {
    wait_until("the name of the site", || {
        notice(browser).is_some_and(|text| text.starts_with("127.0.0.1 is in full screen"))
    });
}

#[track_caller]
fn wait_for_user_notice(browser: &Browser) {
    wait_until("the notice of the user", || {
        notice(browser).as_deref() == Some(BY_USER)
    });
}

/// Tells whether the window shows the notice above the red film.
fn shows_notice(browser: &Browser) -> bool {
    // On the edge of the notice, where there is no letter.
    let place = browser.get(
        "((notice) => {
           const { left, top, height } = notice.getBoundingClientRect();
           const color = getComputedStyle(notice).backgroundColor.match(/\\d+/g).map(Number);
           return [(left + 8) / innerWidth, (top + height / 2) / innerHeight, color];
         })(document.querySelector('.fullscreen-notice'))",
    );
    let [x, y] = [0, 1].map(|index| place[index].as_f64().unwrap());
    json!(browser.color(x, y)) == place[2] && browser.color(0.5, 0.5) == RED
}

#[test]
fn a_page_in_full_screen_is_announced() {
    let site = Site::start(&[("/film", Page(FILM))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/film"));

    page.click("#full");
    wait_for_name(&browser);
    assert_eq!(
        notice(&browser).as_deref(),
        Some("127.0.0.1 is in full screen — press Esc to leave")
    );
    // What Brume draws above a page has a window of its own, which is not in this picture.
    let is_in_picture = !browser.is_native();
    if is_in_picture {
        wait_until("the notice is above the page", || shows_notice(&browser));
    }
    // The mouse stays to the page, even on the notice.
    browser.click_window(0.5, 0.5);
    page.until("clicks === 1");
    if is_in_picture {
        browser.click_window(0.5, 0.04);
    } else {
        browser.click_on_part("Fullscreen");
    }
    page.until("clicks === 2");
    assert_ne!(browser.get("S.window.notice"), json!(null));
    browser.press(&[], VK_ESCAPE, "!S.window.fullscreen && !S.window.notice");
    page.until("!document.fullscreenElement");
    // The interface gets the mouse back: this is the empty part of the list of tabs.
    if browser.is_native() {
        browser.click_on_part("Downloads");
        wait_until("the list", || browser.has_part("ListFrame"));
    } else {
        browser
            .interface()
            .eval("addEventListener('click', () => { window.isClicked = true })");
        browser.click_window(0.05, 0.9);
        browser.until("window.isClicked");
    }
    // Only a page that has the keyboard may fill the screen.
    browser.click_window(0.6, 0.9);
    page.until("document.hasFocus()");

    // Every entry is announced.
    page.click("#full");
    wait_for_name(&browser);
    let start = Instant::now();
    browser.until("!S.window.notice");
    wait_until("the end of the notice", || notice(&browser).is_none());
    let duration = start.elapsed();
    assert!(
        (Duration::from_secs(3)..Duration::from_secs(8)).contains(&duration),
        "{duration:?}"
    );
    assert_eq!(browser.get("S.window.fullscreen"), true);
    wait_until("the page is alone", || browser.color(0.5, 0.04) == RED);
    browser.click_window(0.5, 0.5);
    page.until("clicks === 3");
    browser.press(&[], VK_ESCAPE, "!S.window.fullscreen");
    browser.close();
}

#[test]
fn the_notice_names_the_page_on_the_screen() {
    let site = Site::start(&[
        (
            "/click",
            Page("<script>onclick = () => document.documentElement.requestFullscreen()</script>"),
        ),
        ("/later", Silence),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/click"));
    let later = site.url_of("localhost", "/later");
    browser.send("navigate", json!({ "input": later }));
    browser.until(&format!("S.page.url === '{later}' && S.page.loading"));
    // DevTools does not reach a page that is about to be left.
    browser.click_window(0.6, 0.5);
    wait_for_name(&browser);
    browser.close();
}

#[test]
fn the_full_screen_of_the_user_has_its_own_notice() {
    let site = Site::start(&[("/film", Page(FILM))]);
    let profile = Profile::new("", json!({}));
    // `the_drawn_notice_of_the_user_leaves_the_keyboard_to_the_page` is for the other one.
    let browser = profile.start_with(&["--web"]);
    let user_notice = format!("{TEXT} === '{BY_USER}'");

    // The new tab page is a part of the interface, which stays usable.
    browser
        .interface()
        .eval("window.clicks = 0; addEventListener('click', () => clicks++, true)");
    browser.press(&[], VK_F11, &user_notice);
    browser.until("S.window.notice");
    browser.click_window(0.5, 0.9);
    browser.until("clicks === 1");
    browser.press(&[], VK_F11, "!S.window.fullscreen && !S.window.notice");

    let page = browser.open(&site.url("/film"));
    // The address bar goes away: the page gets the keyboard.
    browser.run("focus-address");
    browser.until("document.hasFocus() && document.activeElement.id === 'address-field'");
    browser.press(&[], VK_F11, &user_notice);
    page.until("document.hasFocus()");
    // The interface can take it back under the notice: what the user types there is not for the page.
    browser.until("S.window.notice?.isShown");
    browser.press(&[VK_CONTROL], VK_K, "V.panel?.name === 'palette'");
    page.until("!document.hasFocus()");
    // For a moment, nobody has the keyboard, and a key would be lost.
    browser.until("document.hasFocus() && document.activeElement.matches('input')");
    browser.press(&[], VK_ESCAPE, "!V.panel");
    page.until("document.hasFocus()");
    // A page that fills this window in its turn is announced. The window stays full after it.
    page.click("#full");
    wait_for_name(&browser);
    page.eval("document.exitFullscreen()");
    browser.until(&user_notice);
    assert_eq!(browser.get("S.window.fullscreen"), true);

    // A question of the page gets the mouse back at once.
    page.click("#full");
    wait_for_name(&browser);
    wait_until("the notice is above the page", || shows_notice(&browser));
    page.eval("setTimeout(() => confirm('?'))");
    browser.until("S.question && document.querySelector('[role=dialog]')");
    // Not a click: the press beside the question closes it, and the engine forgets a click on what is gone.
    browser
        .interface()
        .eval("window.presses = 0; addEventListener('pointerdown', () => presses++, true)");
    wait_until("the question gets the mouse", || {
        browser.click_window(0.5, 0.9);
        browser.get("presses > 0") == true
    });
    browser.close();
}

#[test]
fn the_drawn_notice_of_the_user_leaves_the_keyboard_to_the_page() {
    let site = Site::start(&[("/film", Page(FILM))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--native"]);
    let page = browser.open(&site.url("/film"));
    // The address bar goes away: the page gets the keyboard.
    browser.run("focus-address");
    page.until("!document.hasFocus()");
    browser.press(
        &[],
        VK_F11,
        "S.window.fullscreen && S.window.notice?.isShown",
    );
    wait_for_user_notice(&browser);
    page.until("document.hasFocus()");
    // A page that fills this window in its turn is announced. The window stays full after it.
    page.click("#full");
    wait_for_name(&browser);
    page.eval("document.exitFullscreen()");
    wait_for_user_notice(&browser);
    assert_eq!(browser.get("S.window.fullscreen"), true);

    // A question comes above the page, and gets the keyboard.
    page.eval("setTimeout(() => confirm('?'))");
    wait_until("the question", || browser.has_part("Question"));
    browser.press(&[], VK_ESCAPE, "!S.question");
    browser.until("S.window.fullscreen");
    browser.press(&[], VK_F11, "!S.window.fullscreen && !S.window.notice");
    assert!(!browser.has_page_of_the_interface());
    browser.close();
}

#[test]
fn escape_always_leaves() {
    let site = Site::start(&[("/film", Page(FILM))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/film"));

    // The page keeps the key for itself, and refuses to leave.
    page.eval(
        "full.onclick = async () => {
           document.exitFullscreen = () => {};
           await film.requestFullscreen();
           await navigator.keyboard.lock(['Escape']);
           document.title = 'locked';
         }",
    );
    page.click("#full");
    browser.until("S.page.title === 'locked' && S.window.fullscreen");
    // A short press: the engine itself obeys a long one.
    browser.press(&[], VK_ESCAPE, "true");
    browser.until("!S.window.fullscreen");
    browser.close();
}

#[test]
fn a_late_notice_is_still_shown() {
    let site = Site::start(&[("/film", Page(FILM))]);
    let profile = Profile::new("", json!({}));
    // Only the page of the interface draws on the same graphics card as the others.
    let browser = profile.start_with(&["--web"]);
    let page = browser.open(&site.url("/film"));
    // A page can keep the graphics card busy just after it fills the screen.
    let delay = "window.requestAnimationFrame = (work) => setTimeout(work, 2500)";
    browser.interface().eval(delay);
    page.click("#full");
    wait_for_name(&browser);
    browser.until("S.window.notice.isShown");
    let start = Instant::now();
    wait_until("the notice is above the page", || shows_notice(&browser));
    browser.until("!S.window.notice");
    assert!(start.elapsed() > Duration::from_secs(3));
    browser.close();
}

#[test]
fn what_is_typed_meanwhile_reaches_the_page() {
    let html = "<title>A</title><script>count = 0; onkeydown = () => { count++ }</script>";
    let site = Site::start(&[("/a", Page(html))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    page.until("document.hasFocus()");
    let start = Instant::now();
    let typed = browser.type_during(VK_A, || {
        // On a quick computer, three times are not long enough to type much.
        while start.elapsed() < Duration::from_secs(3) {
            browser.run("fullscreen");
            browser.until("S.window.fullscreen && S.window.notice?.isShown");
            browser.run("fullscreen");
            browser.until("!S.window.fullscreen");
        }
    });
    assert!(typed > 50, "{typed} letters in {:?}", start.elapsed());
    page.until(&format!("count >= {typed}"));
    browser.close();
}

#[test]
fn addresses_and_searches_work_in_full_screen() {
    let site = Site::start(&[
        ("/film", Page(FILM)),
        ("/next", Page("<title>Next</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/film"));
    browser.press(&[], VK_F11, "S.window.fullscreen");
    let height = "document.documentElement.clientHeight";
    let full = page.eval(height);
    let is_full = format!("{height} > {full} * 0.98");

    // The bar takes its place above the page, and gives it back.
    if browser.is_native() {
        browser.press(&[VK_CONTROL], VK_F, "true");
        wait_until("the search", || browser.has_part("Find"));
        let top = browser.part("Find").unwrap()["area"][1].as_i64().unwrap();
        assert!(
            (0..30).contains(&top),
            "the bar is at the top, not at {top}"
        );
        page.until(&format!("!({is_full}) && !document.hasFocus()"));
        browser.press(&[], VK_ESCAPE, "true");
        wait_until("the end of the search", || !browser.has_part("Find"));
    } else {
        let in_field = "document.hasFocus() && document.activeElement.id === 'find-field'";
        browser.press(&[VK_CONTROL], VK_F, in_field);
        let bar = "document.querySelector('.find-bar').getBoundingClientRect()";
        browser.until(&format!("{bar}.height > 30 && {bar}.top === 0"));
        page.until(&format!("!({is_full})"));
        browser.press(&[], VK_ESCAPE, "!V.find");
    }
    page.until(&format!("{is_full} && document.hasFocus()"));

    // The address bar is hidden: the palette replaces it.
    if browser.is_native() {
        browser.press(&[VK_CONTROL], VK_L, "true");
        wait_until("the palette", || browser.has_part("Palette"));
        page.until("!document.hasFocus()");
        browser.type_keys(&site.url("/next"));
    } else {
        browser.press(&[VK_CONTROL], VK_L, "V.panel?.name === 'palette'");
        browser.until("document.hasFocus() && document.activeElement.closest('.palette')");
        browser.interface().type_text(&site.url("/next"));
    }
    browser.press(&[], VK_RETURN, "S.page.title === 'Next'");
    assert_eq!(browser.get("S.window.fullscreen"), true);
    browser.close();
}

#[test]
fn a_page_does_not_fill_the_screen_under_what_is_typed() {
    let site = Site::start(&[
        ("/thief", Page(THIEF)),
        ("/typed", Page("<title>Typed</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/thief"));
    page.until("document.hasFocus()");
    page.click("#start");

    if browser.is_native() {
        browser.press(&[VK_CONTROL], VK_L, "true");
        page.until("!document.hasFocus()");
    } else {
        let in_field = "document.hasFocus() && document.activeElement.id === 'address-field'";
        browser.press(&[VK_CONTROL], VK_L, in_field);
    }
    // The engine can refuse by itself, or let the page enter: Brume then takes it out.
    page.until("asked > 10 && (entered > 0 || refused)");
    println!(
        "{}",
        page.eval("`asked ${asked}, entered ${entered}, refused ${refused}`")
    );
    page.until("!document.fullscreenElement");
    assert_eq!(browser.get("S.window.fullscreen"), false);
    if browser.is_native() {
        browser.type_in_bars("a", "a");
    } else {
        browser.press(&[], VK_A, "document.activeElement.value === 'a'");
    }
    assert_eq!(page.eval("keys.includes('a')"), false);
    browser.close();
}
