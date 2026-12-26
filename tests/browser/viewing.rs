use serde_json::json;

use crate::{
    harness::profile::Profile,
    server::{Answer::*, Site},
    settings_pages::{in_each_style, is_simple},
};

#[test]
fn full_screen() {
    let site = Site::start(&[(
        "/a",
        Page("<button id=full onclick='document.body.requestFullscreen()'>x</button>"),
    )]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    let width = page.eval("innerWidth");
    let fills_the_screen = "innerWidth === screen.width && innerHeight === screen.height";

    browser.run("fullscreen");
    assert_eq!(browser.get("S.window.fullscreen"), true);
    page.until(fills_the_screen);
    browser.run("fullscreen");
    assert_eq!(browser.get("S.window.fullscreen"), false);
    page.until(&format!("innerWidth === {width}"));

    page.click("#full");
    browser.until("S.window.fullscreen");
    page.until(fills_the_screen);
    page.eval("document.exitFullscreen()");
    browser.until("!S.window.fullscreen");
    page.until(&format!("innerWidth === {width}"));
    browser.close();
}

#[test]
fn zoom_and_find() {
    let site = Site::start(&[("/a", Page("<p>word, Word and another word</p>"))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));

    let ratio = page.eval("devicePixelRatio");
    for (action, zoom) in [
        ("zoom-in", 110),
        ("zoom-in", 125),
        ("zoom-out", 110),
        ("zoom-reset", 100),
        ("zoom-out", 90),
    ] {
        browser.run(action);
        assert_eq!(browser.get("S.page.zoom"), zoom);
        page.until(&format!(
            "Math.abs(devicePixelRatio / {ratio} - {zoom} / 100) < 0.01"
        ));
    }

    let find = |term: &str, match_case: bool| {
        browser.send("find", json!({ "term": term, "matchCase": match_case }));
    };
    let found = |expected: &str| browser.until(&format!("S.page.found?.join() === '{expected}'"));
    find("word", false);
    found("1,3");
    browser.send("find-next", json!({ "backwards": false }));
    found("2,3");
    browser.send("find-next", json!({ "backwards": true }));
    found("1,3");
    find("Word", true);
    found("1,1");
    find("absent", false);
    found("0,0");
    browser.send("find-stop", json!({}));
    assert_eq!(browser.get("S.page.found"), json!(null));
    browser.close();
}

#[test]
fn nothing_is_drawn_in_a_minimized_window() {
    let site = Site::start(&[("/a", Page("<title>A</title>"))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    // The drawn bars are not a page: nothing asks them to draw then.
    let interface = (!browser.is_native()).then(|| browser.interface());
    let follows = |state: &str| {
        if let Some(interface) = &interface {
            interface.until(state);
        }
    };
    let hidden = "document.visibilityState === 'hidden'";
    let visible = "document.visibilityState === 'visible'";
    page.until(visible);

    browser.send("window", json!({ "action": "minimize" }));
    page.until(hidden);
    follows(hidden);
    // A page that arrives meanwhile is not drawn either.
    browser.send("navigate", json!({ "input": site.url("/a?again") }));
    browser.until("S.page.url.endsWith('?again') && S.page.painted");
    page.until(hidden);

    // Another start brings the window back.
    assert_eq!(browser.start_again(None), Some(0));
    follows(visible);
    browser.run("close-tab");
    page.until(visible);
    browser.close();
}

#[test]
fn nothing_moves_when_windows_reduces_the_animations() {
    const MOVING: &str = "[...document.images].filter((image) =>
        image.src.includes('/art/trait-') && !image.src.endsWith('-still.png')).length";
    const IS_STILL: &str = "document.getAnimations().every((animation) =>
        animation.playState !== 'running' || animation.timeline instanceof ScrollTimeline)";
    let site = Site::start(&[("/silence", Silence)]);
    for settings in in_each_style(json!({})) {
        let profile = Profile::new("", settings);
        // The engine reduces the animations of a page, not those of the drawn bars.
        let browser = profile.start_with(&["--web"]);
        let interface = browser.interface();
        // The simple style has no moving picture, only what the style sheets move.
        if is_simple(&browser) {
            interface.until("document.images.length");
        } else {
            interface.until(&format!("{MOVING} > 0"));
        }
        let prefer = |value: &str| {
            let feature = json!({ "name": "prefers-reduced-motion", "value": value });
            interface.call(
                "Emulation.setEmulatedMedia",
                json!({ "features": [feature] }),
            );
        };
        prefer("reduce");
        interface.until(&format!("document.images.length && {MOVING} === 0"));

        // A page that loads has the longest animations.
        browser.send("navigate", json!({ "input": site.url("/silence") }));
        interface.until("document.querySelector('.loading .progress')");
        interface.until(IS_STILL);
        assert_eq!(interface.eval(MOVING), 0);
        // The same page moves for everybody else.
        prefer("no-preference");
        interface.until(&format!("!{IS_STILL}"));
        browser.close();
    }
}
