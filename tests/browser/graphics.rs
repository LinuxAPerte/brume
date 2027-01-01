//! The graphics process of the engine is started again when it holds too much memory.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

use serde_json::json;

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{Answer::*, Site},
};

/// Every layer is kept by the graphics card.
const LAYERS: &str = "<title>Layers</title><body style='margin: 0; background: rgb(0, 200, 0)'><script>
    for (let index = 0; index < 40; index++) {
      const layer = document.body.appendChild(document.createElement('div'));
      layer.style = 'position: absolute; width: 1200px; height: 800px; will-change: transform;'
        + 'opacity: 0.01; background: repeating-linear-gradient(1deg, #000, #fff ' + (index + 3) + 'px)';
    }</script>";
/// The page holds the only copy of its film.
const FILM: &str = "<title>Film</title><video muted loop></video><script>
    const film = document.querySelector('video');
    film.onplaying = () => document.title = 'Playing';
    fetch('/clip.mp4').then((answer) => answer.blob()).then((data) => {
      film.src = URL.createObjectURL(data);
      film.play();
    });
    </script>";
const SOUND: &str = "<title>Sound</title><video src=/clip.mp4 loop></video><script>
    const film = document.querySelector('video');
    film.onplaying = () => document.title = 'Playing';
    document.onclick = () => film.play();
    </script>";
/// A call shows a stream, that nothing can give again.
const CALL: &str = "<title>Call</title><video muted></video><script>
    const film = document.querySelector('video');
    const camera = Object.assign(document.createElement('canvas'), { width: 640, height: 360 });
    const context = camera.getContext('2d');
    film.onplaying = () => document.title = 'Playing';
    film.srcObject = camera.captureStream(30);
    film.play();
    setInterval(() => context.fillRect(Math.random() * 600, 9, 9, 9), 50);
    </script>";
/// A film without sound, like the ones that decorate the pages. The page says if it sees a failure.
const CLIP: &str = "<title>Clip</title><body style='margin: 0; background: rgb(0, 200, 0)'>
    <video src=/clip.mp4 muted loop></video><script>
    const film = document.querySelector('video');
    film.onerror = () => document.title = 'Broken';
    film.onplaying = () => document.title = 'Playing';
    film.playbackRate = 2;
    film.play();
    </script>";
/// The hidden pages stay in the engine.
const KEPT: [&str; 2] = ["--sleep-after", "3600,3600"];
/// Longer than the pages must be still before the process is renewed.
const LONG_ENOUGH: Duration = Duration::from_secs(25);

fn is_green([red, green, blue]: [u8; 3]) -> bool {
    green > 150 && red < 100 && blue < 100
}

/// Opens a page behind one that fills the memory of the graphics card.
fn open_behind_layers(browser: &Browser, site: &Site, path: &str, title: &str) -> Option<u64> {
    let address = site.url(path);
    browser.open(&address);
    let page = browser.page(&address);
    wait_until(title, || {
        // A film with sound waits for a click.
        page.click("html");
        page.eval("document.title") == title
    });
    browser.open_tab(&site.url("/layers"));
    wait_until("the page is drawn", || is_green(browser.color(0.6, 0.6)));
    browser.graphics_process()
}

#[test]
fn the_graphics_process_is_renewed_behind_a_picture() {
    let site = Site::start(&[
        ("/layers", Page(LAYERS)),
        ("/text", Page("<title>Text</title>Text")),
        ("/three", Page("<title>3D</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&KEPT);
    let first = open_behind_layers(&browser, &site, "/text", "Text");
    let start = Instant::now();
    let is_over = AtomicBool::new(false);
    let mut covers = Vec::new();
    thread::scope(|scope| {
        let other = scope.spawn(browser.other_program(&is_over));
        while browser.graphics_process() == first && start.elapsed() < 2 * LONG_ENOUGH {
            covers.extend(browser.cover_color(0.6, 0.6));
        }
        covers.extend(browser.cover_color(0.6, 0.6));
        is_over.store(true, Ordering::Relaxed);
        assert!(other.join().unwrap(), "the picture hides another program");
    });
    assert_ne!(
        browser.graphics_process(),
        first,
        "the process is never replaced"
    );
    assert!(
        !covers.is_empty() && covers.iter().all(|color| is_green(*color)),
        "{covers:?}"
    );
    wait_until("the page is drawn again", || {
        is_green(browser.color(0.6, 0.6))
    });
    wait_until("the picture is gone", || {
        browser.cover_color(0.6, 0.6).is_none()
    });
    assert_eq!(browser.graphics_feature("gpu_compositing"), "enabled");
    assert_eq!(browser.graphics_feature("rasterization"), "enabled");
    browser.open(&site.url("/three"));
    let page = browser.page(&site.url("/three"));
    let context = "document.createElement('canvas').getContext('webgl') !== null";
    assert_eq!(page.eval(context), true);
    browser.close();
}

#[test]
fn the_graphics_process_is_renewed_soon_after_the_pages_have_left() {
    let site = Site::start(&[
        ("/layers", Page(LAYERS)),
        ("/one", Page("<title>One</title>")),
        ("/two", Page("<title>Two</title>")),
        ("/three", Page("<title>Three</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--sleep-after", "60,30"]);
    browser.open(&site.url("/one"));
    browser.open_tab(&site.url("/two"));
    browser.open_tab(&site.url("/three"));
    browser.open_tab(&site.url("/layers"));
    let first = browser.graphics_process();
    // The pages leave soon: the process waits for them.
    let views = "S.tabs.list.filter((tab) => tab.sleep !== 'closed').length";
    let start = Instant::now();
    while browser.get(views).as_u64() > Some(2) {
        assert_eq!(browser.graphics_process(), first);
        assert!(start.elapsed() < 2 * LONG_ENOUGH, "the pages stay");
        thread::sleep(Duration::from_millis(50));
    }
    wait_until("the process is replaced", || {
        browser.graphics_process() != first
    });
    browser.close();
}

#[test]
fn the_graphics_process_waits_for_who_uses_the_settings() {
    let site = Site::start(&[("/layers", Page(LAYERS))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&KEPT);
    browser.open(&site.url("/layers"));
    wait_until("the page is drawn", || is_green(browser.color(0.6, 0.6)));
    browser.run("settings");
    browser.until("document.querySelector('.settings-head h1')");
    let interface = browser.interface();
    let first = browser.graphics_process();
    let start = Instant::now();
    while start.elapsed() < LONG_ENOUGH + Duration::from_secs(10) {
        interface.click(".settings-head h1");
        assert_eq!(browser.graphics_process(), first, "{:?}", start.elapsed());
        thread::sleep(Duration::from_secs(1));
    }
    wait_until("the process is replaced", || {
        browser.graphics_process() != first
    });
    browser.close();
}

#[test]
fn the_veil_takes_the_picture_away() {
    let site = Site::start(&[
        ("/layers", Page(LAYERS)),
        ("/text", Page("<title>Text</title>Text")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&KEPT);
    open_behind_layers(&browser, &site, "/text", "Text");
    let start = Instant::now();
    while browser.cover_color(0.6, 0.6).is_none() {
        assert!(start.elapsed() < 2 * LONG_ENOUGH, "no picture was shown");
    }
    browser.run("veil");
    assert_eq!(browser.cover_color(0.6, 0.6), None);
    assert!(!browser.is_captured());
    browser.close();
}

#[test]
fn a_film_a_call_or_a_drawing_keeps_the_graphics_process() {
    let site = Site::start(&[
        ("/layers", Page(LAYERS)),
        ("/film", Page(FILM)),
        ("/sound", Page(SOUND)),
        ("/call", Page(CALL)),
        ("/clip.mp4", Clip),
        ("/drawing", Page("<title>Drawing</title><canvas>")),
    ]);
    thread::scope(|scope| {
        for (path, title) in [
            ("/film", "Playing"),
            ("/sound", "Playing"),
            ("/call", "Playing"),
            ("/drawing", "Drawing"),
        ] {
            let site = &site;
            scope.spawn(move || {
                let profile = Profile::new("", json!({}));
                let browser = profile.start_with(&KEPT);
                let first = open_behind_layers(&browser, site, path, title);
                thread::sleep(LONG_ENOUGH);
                assert_eq!(browser.graphics_process(), first, "{path}");
                browser.close();
            });
        }
    });
}

#[test]
fn a_film_without_sound_goes_on_with_another_graphics_process() {
    let site = Site::start(&[
        ("/layers", Page(LAYERS)),
        ("/clip", Page(CLIP)),
        ("/clip.mp4", Clip),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&KEPT);
    let first = open_behind_layers(&browser, &site, "/clip", "Playing");
    browser.run("previous-tab");
    let start = Instant::now();
    while browser.graphics_process() == first {
        assert!(
            start.elapsed() < 2 * LONG_ENOUGH,
            "the process is never replaced"
        );
    }
    let page = browser.page(&site.url("/clip"));
    page.eval("window.before = film.getVideoPlaybackQuality().totalVideoFrames");
    thread::sleep(Duration::from_secs(2));
    let state = "[film.paused, film.error === null, film.playbackRate, document.title].join()";
    assert_eq!(page.eval(state), "false,true,2,Playing");
    let shown = "film.getVideoPlaybackQuality().totalVideoFrames";
    wait_until("new images are shown", || {
        page.eval(&format!("{shown} > 5")) == true
    });
    browser.close();
}
