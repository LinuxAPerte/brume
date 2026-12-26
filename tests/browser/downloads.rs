use std::{fs, thread, time::Duration};

use serde_json::json;

use crate::{
    harness::{free_port, profile::Profile, wait_until},
    server::{self, Answer::*, Site},
};

/// The blocker counts one request here, unless it takes this page for another one.
const AD: &str = "<title>C</title><script src=/blocked.js></script>";
const STATES: &str = "S.downloads.map((item) => item.state).join()";

#[test]
fn files_are_complete_and_never_overwritten() {
    let site = Site::start(&[
        (
            "/a",
            Page("<title>A</title><a id=file href=/data.bin>x</a>"),
        ),
        ("/data.bin", File),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    page.click("#file");
    browser.until(&format!("{STATES} === 'done'"));
    page.click("#file");
    browser.until(&format!("{STATES} === 'done,done'"));

    let names = browser.get("S.downloads.map((item) => item.name)");
    assert_eq!(names, json!(["data (1).bin", "data.bin"]));
    for name in ["data.bin", "data (1).bin"] {
        let content = fs::read(profile.downloads().join(name)).unwrap();
        assert!(content == server::file(), "{name} is damaged");
    }
    browser.loaded(&site.url("/a"));
    browser.close();
    assert_eq!(fs::read_dir(profile.downloads()).unwrap().count(), 2);
    // Windows knows that the file comes from the Internet, but not from where.
    let mark = profile.downloads().join("data.bin:Zone.Identifier");
    let mark = fs::read_to_string(mark).unwrap();
    assert!(
        mark.contains("ZoneId=3") && !mark.contains("127.0.0.1"),
        "{mark}"
    );
}

#[test]
fn a_running_download_can_be_cancelled() {
    let site = Site::start(&[
        (
            "/a",
            Page("<title>A</title><a id=file href=/slow.bin>x</a>"),
        ),
        ("/slow.bin", SlowFile),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/a")).click("#file");
    browser.until("S.downloads[0]?.state === 'running' && S.downloads[0].received > 0");

    // Leaving would lose the file.
    browser.post("window", json!({ "action": "close" }));
    browser.until("S.question");
    assert_eq!(
        browser.get("S.question"),
        json!({ "kind": "leaving", "count": 1 })
    );
    browser.send("answer-leaving", json!({ "leave": false }));
    assert_eq!(browser.get("S.question"), json!(null));
    assert_eq!(browser.get(STATES), "running");

    let id = browser.get("S.downloads[0].id");
    browser.send("download", json!({ "id": id, "action": "cancel" }));
    browser.until(&format!("{STATES} === 'cancelled'"));
    browser.close();
    assert_eq!(fs::read_dir(profile.downloads()).unwrap().count(), 0);
}

#[test]
fn files_from_a_new_tab_arrive_without_it() {
    const LINKS: &str = "<title>A</title><a id=blank target=_blank href=/blank.bin>x</a>\
        <button id=open onclick=\"window.open('/open.bin')\">x</button>";
    let site = Site::start(&[
        ("/a", Page(LINKS)),
        ("/blank.bin", PacedFile),
        ("/open.bin", PacedFile),
        ("/ad", Page(AD)),
    ]);
    let profile = Profile::new("/blocked.js", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    for (link, count) in [("#blank", 1), ("#open", 2)] {
        page.click(link);
        browser.until(&format!(
            "S.downloads.length === {count} && S.downloads[0].received > 0"
        ));
        assert_eq!(
            browser.get("S.tabs.list.map((tab) => tab.title)"),
            json!(["A"])
        );
    }
    browser.open_tab(&site.url("/ad"));
    browser.until("S.page.blocked === 1");
    browser.until(&format!("{STATES} === 'done,done'"));
    for name in ["blank.bin", "open.bin"] {
        let content = fs::read(profile.downloads().join(name)).unwrap();
        assert!(content == server::file(), "{name} is damaged");
    }
    assert_eq!(browser.get("S.tabs.canReopen"), false);
    browser.close();
}

#[test]
fn a_file_goes_on_when_its_tab_gets_another_view() {
    let site = Site::start(&[
        ("/before", Page("<title>Before</title>")),
        (
            "/a",
            Page("<title>A</title><a id=get href=/paced.bin>x</a>"),
        ),
        ("/paced.bin", PacedFile),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--sleep-after", "1,2"]);
    browser.open(&site.url("/before"));
    browser.open(&site.url("/a"));
    let id = browser.get("S.tabs.active");
    browser.open_tab(&site.url("/before"));
    browser.until("S.tabs.list[0].sleep === 'closed'");
    browser.send("select-tab", json!({ "id": id }));
    browser.loaded(&site.url("/a")).click("#get");
    browser.until("S.downloads[0]?.state === 'running' && S.downloads[0].received > 0");
    browser.run("back");
    browser.loaded(&site.url("/before"));
    browser.until(&format!("{STATES} === 'done'"));
    let content = fs::read(profile.downloads().join("paced.bin")).unwrap();
    assert!(content == server::file());
    browser.close();
}

#[test]
fn closing_a_tab_stops_its_page_but_not_its_download() {
    const BUSY: &str = "<title>B</title><a id=file href=/data.bin>x</a>\
        <script>setInterval(() => fetch('/ping'), 50)</script>";
    let site = Site::start(&[
        ("/busy", Page(BUSY)),
        ("/data.bin", PacedFile),
        ("/ping", Page("")),
        ("/ad", Page(AD)),
    ]);
    let profile = Profile::new("/blocked.js", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/busy")).click("#file");
    browser.until("S.downloads[0]?.received > 0");
    browser.run("close-tab");
    browser.until("S.page.kind === 'new-tab'");
    assert_eq!(browser.get("S.tabs.list.length"), 1);

    browser.open_tab(&site.url("/ad"));
    browser.until("S.page.blocked === 1");
    let pings = site.count("/ping");
    browser.until(&format!("{STATES} === 'done'"));
    assert_eq!(site.count("/ping"), pings);
    assert!(fs::read(profile.downloads().join("data.bin")).unwrap() == server::file());
    browser.close();
}

#[test]
fn a_file_can_be_asked_again_from_any_screen() {
    let site = Site::start(&[
        (
            "/a",
            Page("<title>A</title><a id=file href=/slow.bin>x</a>"),
        ),
        ("/slow.bin", SlowFile),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/a")).click("#file");
    let mut site = Some(site);
    for screen in ["settings", "new-tab", "new-tab"] {
        browser.until("S.downloads[0]?.state === 'running'");
        let id = browser.get("S.downloads[0].id");
        browser.send("download", json!({ "id": id, "action": "cancel" }));
        browser.until(&format!("{STATES} === 'cancelled'"));
        browser.run(screen);
        browser.until(&format!("S.page.kind === '{screen}'"));
        let tabs = browser.get("S.tabs.list.length").as_u64().unwrap();
        let last = tabs == 4;
        if last {
            // The item stays as long as nothing replaces it.
            drop(site.take());
        }
        browser.send("download", json!({ "id": id, "action": "retry" }));
        if last {
            browser.until("S.tabs.list.some((tab) => tab.problem)");
            assert_eq!(
                browser.get("S.downloads.map((item) => item.id)"),
                json!([id])
            );
        } else {
            browser.until(&format!("S.downloads[0].id !== {id}"));
            assert_eq!(browser.get("S.downloads.length"), 1);
            browser.until(&format!("S.tabs.list.length === {tabs}"));
        }
        assert_eq!(browser.get("S.page.kind"), screen);
    }
    browser.close();
}

#[test]
fn an_interrupted_download_can_be_resumed_without_its_tab() {
    const LINKS: &str = "<title>A</title><a id=at-once href=/at-once.txt>x</a>\
        <a id=later href=/later.txt>x</a>";
    let site = Site::start(&[
        ("/a", Page(LINKS)),
        ("/at-once.txt", CutFile(0)),
        ("/later.txt", CutFile(1500)),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    for (link, file, count) in [("#at-once", "/at-once.txt", 1), ("#later", "/later.txt", 2)] {
        site.mend(false);
        browser.open(&site.url("/a")).click(link);
        browser.until(&format!("S.downloads.length >= {count}"));
        browser.run("close-tab");
        // The engine first tries again by itself. It is still the same download.
        wait_until("the engine gives up", || {
            let requests = site.count(file);
            thread::sleep(Duration::from_millis(500));
            let failed = format!("S.downloads.length === {count} && {STATES}.startsWith('failed')");
            site.count(file) == requests && browser.get(&failed) == true
        });
        assert_eq!(browser.get("S.downloads[0].canResume"), true);

        site.mend(true);
        let id = browser.get("S.downloads[0].id");
        browser.send("download", json!({ "id": id, "action": "resume" }));
        browser.until("S.downloads[0].state === 'done'");
        assert_eq!(browser.get("S.downloads.length"), count);
        let name = browser.get("S.downloads[0].name");
        let content = fs::read(profile.downloads().join(name.as_str().unwrap())).unwrap();
        assert!(content == server::file(), "{name} is damaged");
    }
    assert_eq!(browser.get("S.downloads[0].name"), "later.txt");
    browser.close();
}

#[test]
fn the_panel_keeps_the_keyboard_once_emptied() {
    let site = Site::start(&[
        (
            "/a",
            Page("<title>A</title><a id=file href=/data.bin>x</a>"),
        ),
        ("/data.bin", File),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/a")).click("#file");
    browser.until(&format!("{STATES} === 'done'"));

    if browser.is_native() {
        browser.click_on_part("Downloads");
        wait_until("the list", || browser.has_part("ForgetDownloads"));
        browser.click_on_part("ForgetDownloads");
        browser.until("S.downloads.length === 0");
        assert!(browser.has_part("ListFrame"));
        browser.run("find");
        wait_until("the search", || browser.has_part("Find"));
        assert!(!browser.has_part("ListFrame"));
        assert!(!browser.has_page_of_the_interface());
        return browser.close();
    }
    let interface = browser.interface();
    interface.click("#downloads-button");
    interface.until("document.querySelector('.downloads-panel')");
    interface.click(".downloads-panel .is-small");
    browser.until("S.downloads.length === 0");
    interface.until("document.querySelector('.downloads-panel').contains(document.activeElement)");

    // Another command takes its place.
    browser.run("find");
    interface.until("document.activeElement.id === 'find-field'");
    interface.until("!document.querySelector('.downloads-panel')");
    browser.close();
}

#[test]
fn a_second_request_that_fails_does_not_replace_the_first() {
    const FRAMES: &str = "<title>A</title><body><button onclick=\"document.body.append(
        Object.assign(document.createElement('iframe'), { src: '/data.bin' }))\">x</button>";
    let site = Site::start(&[("/a", Page(FRAMES)), ("/data.bin", HeldFile)]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    page.click("button");
    wait_until("the first file is asked", || site.count("/data.bin") == 1);
    page.click("button");
    browser.until(&format!("{STATES} === 'failed'"));
    site.mend(true);
    browser.until("S.question?.permission === 'downloads'");
    let id = browser.get("S.question.id");
    browser.send(
        "answer-permission",
        json!({ "id": id, "allow": true, "remember": false }),
    );
    browser.until(&format!("{STATES} === 'done,failed'"));
    let content = fs::read(profile.downloads().join("data.bin")).unwrap();
    assert!(content == server::file());
    browser.close();
}

#[test]
fn a_file_of_a_script_cannot_be_asked_again() {
    const MADE: &str = "<title>A</title><a download=made.txt>x</a>
        <script>document.querySelector('a').href = URL.createObjectURL(new Blob(['made']))</script>";
    let site = Site::start(&[("/a", Page(MADE))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/a")).click("a");
    browser.until(&format!("{STATES} === 'done'"));
    assert_eq!(browser.get("S.downloads[0].canRetry"), false);
    browser.close();
}

#[test]
fn a_folder_written_with_slashes_receives_the_files() {
    let site = Site::start(&[
        ("/a", Page("<title>A</title><a href=/data.bin>x</a>")),
        ("/data.bin", File),
    ]);
    let profile = Profile::new("", json!({}));
    let settings = profile.data().join("settings.json");
    let chosen = profile.downloads().display().to_string().replace('\\', "/");
    fs::write(&settings, json!({ "downloadFolder": chosen }).to_string()).unwrap();
    let browser = profile.start();
    browser.open(&site.url("/a")).click("a");
    browser.until("S.downloads[0]?.state === 'done'");
    let content = fs::read(profile.downloads().join("data.bin")).unwrap();
    assert!(content == server::file());
    browser.close();
}

#[test]
fn nothing_is_saved_elsewhere_than_in_the_chosen_folder() {
    let site = Site::start(&[
        ("/a", Page("<title>A</title><a href=/data.bin>x</a>")),
        ("/data.bin", File),
    ]);
    // Not a folder, so the engine cannot make it again.
    let chosen = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let profile = Profile::new("", json!({ "downloadFolder": chosen }));
    let browser = profile.start();
    browser.open(&site.url("/a")).click("a");
    wait_until("the message", || browser.has_message());
    assert_eq!(browser.get("S.downloads"), json!([]));
    assert_eq!(browser.get("S.page.title"), "A");
    browser.close();
}

#[test]
fn a_file_brings_back_the_page_behind_a_message() {
    let link = "<title>A</title><a id=link target=_blank href=/b>x</a>";
    let site = Site::start(&[
        ("/a", Page(link)),
        ("/b", Page("<title>B</title>")),
        ("/file.txt", File),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let save = |count: usize| {
        browser.send("navigate", json!({ "input": site.url("/file.txt") }));
        browser.until(&format!(
            "S.downloads.length === {count} && S.downloads[0].state === 'done' && !S.page.loading"
        ));
    };
    browser.open(&site.url("/a"));
    browser.send("navigate", json!({ "input": "http://site.test/" }));
    assert_eq!(browser.problem()["kind"], "unencrypted");
    save(1);
    let shown = json!([null, true, site.url("/a"), "A"]);
    assert_eq!(
        browser.get("[S.page.problem, S.page.painted, S.page.url, S.page.title]"),
        shown
    );

    // The tab keeps its history, even when it was opened by another one.
    browser.page(&site.url("/a")).click("#link");
    browser.until("S.tabs.list.length === 2 && S.page.title === 'B'");
    let closed = format!("http://127.0.0.1:{}/", free_port());
    browser.send("navigate", json!({ "input": closed }));
    assert_eq!(browser.problem()["kind"], "load");
    save(2);
    browser.until("S.tabs.list.length === 2 && S.page.kind === 'new-tab'");
    browser.run("back");
    browser.until("S.page.kind === 'page' && S.page.title === 'B' && S.page.painted");
    browser.close();
}

#[test]
fn a_file_that_ends_before_its_size_is_never_shown_as_received() {
    let site = Site::start(&[
        (
            "/a",
            Page("<title>A</title><a id=file href=/short.bin>x</a>"),
        ),
        ("/short.bin", ShortFile),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/a")).click("#file");
    browser.until("S.downloads.length === 1 && S.downloads[0].state !== 'running'");
    assert_eq!(browser.get(STATES), "failed");
    // The engine erases what it received just after it has given up.
    wait_until("nothing stays in the folder", || {
        fs::read_dir(profile.downloads()).unwrap().count() == 0
    });
    browser.close();
}
