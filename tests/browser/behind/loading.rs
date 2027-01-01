//! Outside of the economical mode, a tab opened behind the page loads at once, and then sleeps like the others.

use std::{fs, thread::sleep, time::Duration};

use serde_json::{Value, json};

use super::{choose_last, last, open_behind};
use crate::{
    harness::profile::Profile,
    server::{self, Answer::*, Site},
};

const LINKS: &str =
    "<title>Links</title><a id=link href=/target>A page</a> <a id=file href=/file.bin>File</a>
    <a id=films href=/films>Films</a> <a id=part href='/tall#part'>Part</a>";
const TARGET: &str = "<title>Target</title><script src=/blocked.js></script>";
const FILMS: &str = "<title>Films</title>
    <video id=loud src=/clip.mp4 autoplay loop></video><video id=asked src=/clip.mp4 loop></video>
    <video id=silent src=/clip.mp4 autoplay muted loop></video><script>
      const audio = new AudioContext();
      const tone = audio.createOscillator();
      tone.connect(audio.destination);
      tone.start();
      asked.play().catch(() => {});
    </script>";
const TALL: &str = "<title>Tall</title><link rel=icon href=/icon><body style='height: 9000px'>
    <p id=part style='margin-top: 4000px'>Part";

fn site() -> Site {
    Site::start(&[
        ("/links", Page(LINKS)),
        ("/target", Page(TARGET)),
        ("/file.bin", PacedFile),
        ("/films", Page(FILMS)),
        ("/clip.mp4", Clip),
        ("/tall", Page(TALL)),
        ("/icon", Image),
    ])
}

#[test]
fn a_tab_opened_behind_loads_before_it_is_chosen() {
    for mode in ["balanced", "off"] {
        let site = site();
        let profile = Profile::new("/blocked.js", json!({ "memorySaver": mode }));
        let browser = profile.start();
        let links = browser.open(&site.url("/links"));
        let size = "[innerWidth, innerHeight].join()";
        // Before Brume says above the page that another tab has it too.
        let shown = links.eval(size);
        for (tabs, way) in [(2, "menu"), (3, "ctrl"), (4, "middle"), (5, "address")] {
            match way {
                "menu" => open_behind(&browser, &site, "#link", tabs),
                "ctrl" => links.ctrl_click("#link"),
                "middle" => links.middle_click("#link"),
                _ => browser.send(
                    "navigate",
                    json!({ "input": site.url("/target"), "newTab": true, "background": true }),
                ),
            }
            browser.until(&format!(
                "S.tabs.list.length === {tabs} && S.tabs.list.every((tab) => !tab.loading)
                 && S.tabs.list.filter((tab) => tab.title === 'Target').length === {tabs} - 1"
            ));
            assert_eq!(site.count("/target"), tabs - 1, "{mode}, {way}");
            assert_eq!(browser.get("S.page.title"), "Links", "{mode}, {way}");
            if way == "menu" {
                // The others are opened under a notice, which says that this page is already in another tab.
                let page = browser.page(&site.url("/target"));
                assert_eq!(page.eval(size), shown, "{mode}");
            }
        }
        assert_eq!(browser.get("S.tabs.list.some((tab) => tab.waiting)"), false);
        assert_eq!(site.count("/blocked.js"), 0);
        let page = browser.page(&site.url("/target"));
        assert_eq!(page.eval("document.visibilityState"), "hidden");

        choose_last(&browser);
        let page = browser.loaded(&site.url("/target"));
        assert_eq!(page.eval("opener"), Value::Null);
        assert_eq!(site.count("/target"), 4);
        // Once the notice is gone, it has the whole place.
        page.until(&format!("{size} === {shown}"));
        browser.close();
    }
}

#[test]
fn a_file_opened_behind_only_waits_in_the_economical_mode() {
    let site = site();
    let profile = Profile::new("", json!({ "memorySaver": "economical" }));
    let browser = profile.start();
    let links = browser.open(&site.url("/links"));
    links.ctrl_click("#file");
    browser.until("S.tabs.list.length === 2");
    sleep(Duration::from_secs(1));
    assert_eq!(site.count("/file.bin"), 0);
    browser.send("close-tab", json!({ "id": last(&browser, "id") }));
    browser.until("S.tabs.list.length === 1");

    browser.set("memorySaver", json!("balanced"));
    links.ctrl_click("#file");
    browser.until("S.downloads.length === 1 && S.downloads[0].state === 'done'");
    let titles = browser.get("S.tabs.list.map((tab) => tab.title)");
    assert_eq!(titles, json!(["Links"]));
    let content = fs::read(profile.downloads().join("file.bin")).unwrap();
    assert!(content == server::file(), "the file is damaged");
    browser.close();
}

#[test]
fn nothing_plays_in_a_tab_that_was_never_seen() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let links = browser.open(&site.url("/links"));
    links.ctrl_click("#films");
    browser.until("S.tabs.list.at(-1).title === 'Films'");
    let page = browser.page(&site.url("/films"));
    page.until("document.readyState === 'complete'");
    sleep(Duration::from_secs(2));
    let heard =
        "[loud.paused, loud.currentTime, asked.paused, asked.currentTime, audio.state].join()";
    assert_eq!(page.eval(heard), "true,0,true,0,suspended");
    assert_eq!(page.eval("silent.currentTime"), 0);
    assert_eq!(last(&browser, "playing"), false);

    // Once on the screen, the page is as its owner made it.
    choose_last(&browser);
    let page = browser.loaded(&site.url("/films"));
    page.until("silent.currentTime > 0");
    page.click("html");
    page.eval("loud.play(), 0");
    page.until("loud.currentTime > 0");
    browser.close();
}

#[test]
fn a_tab_that_was_never_seen_is_stopped_but_never_closed() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--sleep-after", "1,3"]);
    let links = browser.open(&site.url("/links"));
    links.ctrl_click("#part");
    browser.until("S.tabs.list.at(-1).title === 'Tall' && S.tabs.list.at(-1).icon");
    let page = browser.page(&site.url("/tall#part"));
    page.until("scrollY > 3000");
    let place = page.eval("scrollY");
    let state = "(({ title, sleep, icon }) => [title, sleep, !!icon])
        (S.tabs.list.find((tab) => tab.title === 'Tall'))";

    // The other hidden tabs have been out of sight for less time.
    browser.open_tab(&site.url("/target"));
    browser.open_tab(&site.url("/icon"));
    browser.until("S.tabs.list.filter((tab) => tab.sleep === 'closed').length === 2");
    sleep(Duration::from_secs(2));
    assert_eq!(browser.get(state), json!(["Tall", "suspended", true]));

    let choose = || {
        let id = browser.get("S.tabs.list.find((tab) => tab.title === 'Tall').id");
        browser.send("select-tab", json!({ "id": id }));
        browser.loaded(&site.url("/tall#part"))
    };
    assert_eq!(choose().eval("scrollY"), place);
    assert_eq!(site.count("/tall"), 1);

    // Now that the user has seen it, it is a tab like the others.
    browser.open_tab(&site.url("/target"));
    browser.until(&format!("{state}[1] === 'closed'"));
    assert_eq!(browser.get(state), json!(["Tall", "closed", true]));
    choose().until(&format!("scrollY === {place}"));
    assert_eq!(site.count("/tall"), 2);
    browser.close();
}
