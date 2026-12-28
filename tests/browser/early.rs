//! The view of a page is made before the page can be opened, without asking anything to any site before the blocker
//! is ready.

use std::{
    fs,
    path::Path,
    thread,
    time::{Duration, UNIX_EPOCH},
};

use serde_json::json;

use crate::{
    harness::{accidents::Stuck, profile::Profile, wait_until},
    server::{
        Answer::{Page, Script},
        Site,
    },
};

/// Asks a tracker for a script as soon as it arrives.
const TRACKED: &str = "<!doctype html><title>Tracked</title><script>
document.write(`<script src='http://ads.localhost:${location.port}/tracker'><\\/script>`);
</script>";

/// Says who did not answer.
struct ShownOnFailure<'a>(&'a Path);

impl Drop for ShownOnFailure<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            println!("{}", fs::read_to_string(self.0).unwrap_or_default());
        }
    }
}

/// First time of a step in the file of `--timeline`, in milliseconds since 1970.
fn time_of(step: &str, timeline: &Path) -> u128 {
    let lines = fs::read_to_string(timeline).unwrap();
    let mut lines = lines
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>());
    let line = lines.find(|line| line[2] == step);
    line.expect(step)[0].parse().unwrap()
}

#[test]
fn a_page_that_waits_for_a_late_blocker_stays_closed_and_says_why() {
    let site = Site::start(&[("/first", Page(TRACKED)), ("/tracker", Script("alert(1)"))]);
    let profile = Profile::new("||ads.localhost^", json!({ "language": "english" }));
    let stuck = Stuck::new(&profile.data().join("blocker/extension/control.js"));
    let address = site.url("/first");
    let browser = profile.launch(&[&address]);
    let is_told = || {
        const WORDS: &str = "The blocker is slow to start";
        if browser.is_native() {
            let messages = browser.names_of("Notice");
            messages.iter().any(|message| message.contains(WORDS))
        } else {
            let shown = "document.querySelector('.toast')?.textContent ?? ''";
            browser
                .interface()
                .eval(shown)
                .as_str()
                .unwrap()
                .contains(WORDS)
        }
    };
    wait_until("the message", is_told);
    // Longer than a message stays.
    thread::sleep(Duration::from_secs(8));
    assert!(is_told());
    assert_eq!(site.requests(), []);
    drop(stuck);
    browser.wait_for_the_interface();
    browser.loaded(&address);
    browser.until("S.page.blocked === 1");
    browser.close();
    assert!(site.requests().iter().all(|one| one.path != "/tracker"));
}

#[test]
fn the_first_page_waits_for_the_blocker_but_its_view_does_not() {
    let site = Site::start(&[("/first", Page(TRACKED)), ("/tracker", Script("alert(1)"))]);
    // Enough rules to keep the engine busy for a while.
    let filters: String = (0..40_000)
        .map(|number| format!("||tracker-{number}.example^\n"))
        .collect();
    let profile = Profile::new(&(filters + "||ads.localhost^"), json!({}));
    let timeline = profile.data().with_file_name("timeline.txt");
    let address = site.url("/first");
    // The second start finds the rules of the first one.
    for _ in 0..2 {
        let _ = fs::remove_file(&timeline);
        site.forget();
        let browser = profile.start_with(&["--timeline", timeline.to_str().unwrap(), &address]);
        browser.loaded(&address);
        browser.until("S.page.blocked === 1");
        browser.close();
        let requests = site.requests();
        let first = requests.iter().map(|request| request.at).min().unwrap();
        let first = first.duration_since(UNIX_EPOCH).unwrap().as_millis();
        let ready = time_of("the blocker is ready", &timeline);
        assert!(first >= ready, "{} ms too early", ready - first);
        assert_eq!(site.count("/tracker"), 0);
        let asked = time_of("the view of a page is asked for", &timeline);
        assert!(asked < ready, "{} ms too late", asked - ready);
    }
}

#[test]
fn a_view_made_while_typing_is_used_or_goes_away() {
    let site = Site::start(&[("/typed", Page("<title>Typed</title>"))]);
    let profile = Profile::new("", json!({}));
    let timeline = profile.data().with_file_name("timeline.txt");
    let browser = profile.start_with(&["--timeline", timeline.to_str().unwrap()]);
    let created = || {
        let lines = fs::read_to_string(&timeline).unwrap();
        lines.matches("the view of a page is created").count()
    };
    // It is hidden: only the engine knows about it.
    let before = browser.pages_of_the_engine();
    assert_eq!(created(), 0);
    browser.send("guess", json!({ "input": "typed" }));
    wait_until("the view is made", || {
        browser.pages_of_the_engine() > before
    });
    // Nothing was opened for ten seconds.
    wait_until("the view is closed", || {
        browser.pages_of_the_engine() == before
    });
    assert_eq!(created(), 1);

    browser.send("guess", json!({ "input": "typed" }));
    wait_until("the view is made again", || created() == 2);
    let address = site.url("/typed");
    browser.open(&address);
    browser.loaded(&address);
    // The page took this view, and no other.
    assert_eq!(created(), 2);
    browser.close();
}

#[test]
fn an_engine_that_stops_while_a_view_is_made_leaves_nothing() {
    let profile = Profile::new("", json!({}));
    let timeline = profile.data().with_file_name("timeline.txt");
    let _shown = ShownOnFailure(&timeline);
    for round in 0..3 {
        let _ = fs::remove_file(&timeline);
        let mut browser = profile.start_with(&["--timeline", timeline.to_str().unwrap()]);
        browser.post("guess", json!({ "input": "typed" }));
        browser.crash_engine();
        let steps = Steps(&timeline, round);
        browser.wait_for_new_engine();
        drop(steps);
        browser.close();
        let names = fs::read_dir(profile.data()).unwrap();
        let mut names = names.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        assert!(!names.any(|name| name.starts_with("engine")));
    }
}

/// Prints the steps when it is dropped, even by a failure: they say who did not answer.
struct Steps<'a>(&'a Path, u32);

impl Drop for Steps<'_> {
    fn drop(&mut self) {
        let steps = fs::read_to_string(self.0).unwrap_or_default();
        println!("round {}:\n{steps}", self.1);
    }
}
