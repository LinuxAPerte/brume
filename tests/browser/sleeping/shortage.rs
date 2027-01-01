//! A computer that has almost no memory left.

use std::{fs, path::PathBuf, thread::sleep, time::Duration};

use serde_json::json;

use super::{select, site, step, wait_for_step};
use crate::{
    harness::{
        Browser,
        profile::{Profile, devices},
    },
    server::{Answer::*, Site},
};

/// Its bytes are not all the same: Windows could keep them in less.
const HEAVY: &str = "<title>Heavy</title><script>
    window.kept = new Uint32Array(5e7);
    for (let place = 0; place < kept.length; place++) kept[place] = place * 2654435761;
    </script>";
const GIVES: &str = "<title>Gives</title><a href=/file id=press>x</a>";
const LIGHT: [&str; 4] = ["One", "Two", "Three", "Four"];

/// The figure that the browser reads instead of the one of Windows.
struct Memory(PathBuf);

impl Memory {
    fn of(profile: &Profile) -> Self {
        let file = profile.downloads().with_file_name("memory.txt");
        fs::write(&file, "50").unwrap();
        Self(file)
    }

    /// Without a shortage, nothing would close here.
    fn start<'a>(&self, profile: &'a Profile) -> Browser<'a> {
        let file = self.0.to_str().unwrap();
        let options = ["--sleep-after", "600,600", "--memory-file", file];
        profile.start_with(&[&options, devices()].concat())
    }

    fn is_short(&self) {
        fs::write(&self.0, "5").unwrap();
    }
}

/// A page that was only read is closed, then the others have their turn twice. The bubbles, which only exist on Linux, have the
/// same trial in `tests/linux/memory.rs`.
fn wait_until_a_read_page_closes(browser: &Browser, site: &Site, memory: &Memory) {
    browser.open_tab(&site.url("/before"));
    browser.open_tab(&site.url("/next"));
    browser.open_tab(&site.url("/front"));
    memory.is_short();
    wait_for_step(browser, "Before", "closed");
    sleep(Duration::from_secs(12));
}

#[test]
fn the_heaviest_tab_goes_first_and_a_text_stays() {
    let titles = LIGHT.map(|title| format!("<title>{title}</title>"));
    let pages = Site::start(&[
        ("/One", Page(titles[0].clone().leak())),
        ("/Two", Page(titles[1].clone().leak())),
        ("/Three", Page(titles[2].clone().leak())),
        ("/Four", Page(titles[3].clone().leak())),
        ("/heavy", Page(HEAVY)),
    ]);
    let site = site();
    let profile = Profile::new("", json!({}));
    let memory = Memory::of(&profile);
    let browser = memory.start(&profile);
    let page = browser.open(&site.url("/form"));
    page.eval("document.querySelector('#text').focus()");
    page.type_text("unfinished");
    for title in LIGHT {
        browser.open_tab(&pages.url(&format!("/{title}")));
    }
    browser.open_tab(&pages.url("/heavy"));
    browser.open_tab(&site.url("/next"));
    browser.open_tab(&site.url("/front"));
    // All of them could go, and none does.
    sleep(Duration::from_secs(16));
    for title in ["Heavy"].iter().chain(&LIGHT) {
        assert_ne!(browser.get(&step(title)), "closed", "{title}");
    }

    memory.is_short();
    wait_for_step(&browser, "Heavy", "closed");
    // Three go at once, so two of the four light ones wait for the next look at the memory.
    let closed = LIGHT.map(|title| browser.get(&step(title)) == "closed");
    assert!(
        closed.iter().filter(|is_closed| **is_closed).count() <= 2,
        "{closed:?}"
    );
    for title in LIGHT {
        wait_for_step(&browser, title, "closed");
    }
    assert_eq!(browser.get(&step("Form")), "awake");
    let told = "[...document.querySelectorAll('[data-tab]')].filter((tab) => tab.title.includes('short of memory')).length";
    browser.until(&format!("{told} === 5"));
    // The user often comes back to the last one.
    assert_ne!(browser.get(&step("Next")), "closed");
    select(&browser, "One");
    browser.loaded(&pages.url("/One"));
    assert_eq!(pages.count("/One"), 2);
    browser.close_with_a_text();
}

#[test]
fn a_sound_a_call_and_a_file_stay_when_the_memory_is_short() {
    let gives = Site::start(&[("/gives", Page(GIVES)), ("/file", SlowFile)]);
    let site = site();
    let profile = Profile::new("", json!({}));
    let memory = Memory::of(&profile);
    let browser = memory.start(&profile);
    browser.open(&site.url("/sound")).click("#play");
    browser.until("S.tabs.list[0].playing");
    browser.open_tab(&site.url("/call")).click("#ask");
    browser.until("S.question?.permission === 'microphone'");
    let question = browser.get("S.question.id");
    let answer = json!({ "id": question, "allow": true, "remember": false });
    browser.send("answer-permission", answer);
    browser.until("S.page.title === 'answered'");
    browser.open_tab(&gives.url("/gives")).click("#press");
    browser.until("S.downloads.length === 1");
    wait_until_a_read_page_closes(&browser, &site, &memory);
    for title in ["Sound", "answered", "Gives"] {
        assert_eq!(browser.get(&step(title)), "awake", "{title}");
    }
    browser.close_anyway();
}
