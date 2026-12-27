//! Downloaded files that can harm the computer.

use std::{fs, path::Path, thread, time::Duration};

use serde_json::json;

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{self, Answer::*, Site},
};

const STATES: &str = "S.downloads.map((item) => item.state).join()";

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn answer(browser: &Browser, action: &str) {
    let id = browser.get("S.downloads[0].id");
    browser.send("download", json!({ "id": id, "action": action }));
}

/// Only a file that is described can be kept.
fn keep(browser: &Browser) {
    browser.until("S.downloads[0].inspection?.state === 'done'");
    answer(browser, "keep");
}

#[test]
fn they_wait_for_an_answer() {
    const LINKS: &str = "<title>A</title><a id=exe href=/setup.exe>x</a>\
        <a id=dll target=_blank href=/lib.dll>x</a><a id=ini href=/conf.ini>x</a>";
    let site = Site::start(&[
        ("/a", Page(LINKS)),
        ("/setup.exe", File),
        ("/lib.dll", PacedFile),
        ("/conf.ini", File),
    ]);
    let profile = Profile::new("", json!({}));
    let waiting = profile.data().join("waiting");
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    for (link, count) in [("#exe", 1), ("#dll", 2), ("#ini", 3)] {
        page.click(link);
        browser.until(&format!(
            "S.downloads.length === {count} && S.downloads[0].state === 'dangerous'"
        ));
        wait_until("the list", || is_listed(&browser));
        browser.run("downloads");
        wait_until("the end of the list", || !is_listed(&browser));
    }
    assert_eq!(browser.get("S.tabs.list.length"), 1);
    // Nothing is in the folder of the user, and Windows starts none of the names of the others.
    assert!(names(&profile.downloads()).is_empty());
    let held = names(&waiting);
    assert_eq!(held.len(), 3);
    assert!(held.iter().all(|name| name.ends_with(".brume")), "{held:?}");

    // Leaving would lose them.
    browser.post("window", json!({ "action": "close" }));
    browser.until("S.question");
    assert_eq!(browser.get("S.question.count"), 3);
    browser.send("answer-leaving", json!({ "leave": false }));

    browser.until("S.downloads.every((item) => item.inspection.state === 'done')");
    assert_eq!(
        browser.get("S.downloads.map((item) => item.inspection.signature.state).join()"),
        "absent,absent,absent"
    );
    browser.run("downloads");
    if browser.is_native() {
        answer_in_bars(&browser);
    } else {
        answer_in_page(&browser);
    }
    for name in ["setup.exe", "lib.dll"] {
        let path = profile.downloads().join(name);
        let content = fs::read(&path).unwrap();
        assert!(content == server::file(), "{name} is damaged");
        let mark = fs::read_to_string(format!("{}:Zone.Identifier", path.display())).unwrap();
        assert!(mark.contains("ZoneId=3") && !mark.contains("127.0.0.1"));
    }
    assert!(names(&waiting).is_empty());
    browser.close();
    assert_eq!(names(&profile.downloads()), ["lib.dll", "setup.exe"]);
}

/// Deletes the last file, and keeps the others.
fn answer_in_page(browser: &Browser) {
    let interface = browser.interface();
    for (button, states) in [
        (
            ".download:nth-child(1) .is-primary",
            "deleted,dangerous,dangerous",
        ),
        (
            ".download:nth-child(2) .is-decision .button",
            "deleted,done,dangerous",
        ),
        (
            ".download:nth-child(3) .is-decision .button",
            "deleted,done,done",
        ),
    ] {
        // The panel is not as high as three of these files.
        interface.eval(&format!(
            "document.querySelector('{button}').scrollIntoView({{ block: 'nearest' }})"
        ));
        if button.contains("is-decision") {
            interface.allow(button);
        } else {
            interface.click(button);
        }
        // The panel is shorter after each answer: the next button moves.
        browser.until(&format!("{STATES} === '{states}'"));
    }
}

/// The same in the bars that Brume draws. The bar of the first file that waits is always in sight.
fn answer_in_bars(browser: &Browser) {
    for (rank, action, states) in [
        (0, "Delete", "deleted,dangerous,dangerous"),
        (1, "Keep", "deleted,done,dangerous"),
        (2, "Keep", "deleted,done,done"),
    ] {
        let id = browser.get(&format!("S.downloads[{rank}].id"));
        browser.allow_part(&format!("UseDownload({id}, {action})"));
        browser.until(&format!("{STATES} === '{states}'"));
    }
    assert!(!browser.has_page_of_the_interface());
}

/// The list of the downloads is open.
fn is_listed(browser: &Browser) -> bool {
    if browser.is_native() {
        browser.has_part("ListFrame")
    } else {
        browser.get("Boolean(document.querySelector('.downloads-panel'))") == true
    }
}

#[test]
fn nothing_starts_them_and_nothing_stays_without_an_answer() {
    const SCRIPT: &str = "@echo started> \"%~dp0started.txt\"\r\n";
    let site = Site::start(&[
        ("/a", Page("<title>A</title><a href=/run.cmd>x</a>")),
        ("/run.cmd", Program(SCRIPT)),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    page.click("a");
    browser.until(&format!("{STATES} === 'dangerous'"));
    answer(&browser, "open");
    keep(&browser);
    browser.until(&format!("{STATES} === 'done'"));
    answer(&browser, "open");
    thread::sleep(Duration::from_secs(1));
    assert_eq!(names(&profile.downloads()), ["run.cmd"]);

    page.click("a");
    browser.until(&format!("{STATES} === 'dangerous,done'"));
    browser.close_anyway();
    assert_eq!(names(&profile.downloads()), ["run.cmd"]);
    assert!(!profile.data().join("waiting").exists());
}

#[test]
fn their_names_cannot_lie() {
    // The direction of the text turns "fdp.exe" into "exe.pdf"; the spaces push the end out of sight.
    const LINKS: &str = "<title>A</title>\
        <a id=turned href='/facture%E2%80%AEfdp.exe'>x</a>\
        <a id=pushed href='/facture.pdf%20%20%20%20%20%20%20%20%20%20%20%20%20%20.scr'>x</a>\
        <a id=quoted href='/l%27%C3%A9t%C3%A9%20%26%20%5Eco%5E%20%25PATH%25.bat'>x</a>";
    let site = Site::start(&[
        ("/a", Page(LINKS)),
        ("/facture%E2%80%AEfdp.exe", File),
        (
            "/facture.pdf%20%20%20%20%20%20%20%20%20%20%20%20%20%20.scr",
            File,
        ),
        ("/l%27%C3%A9t%C3%A9%20%26%20%5Eco%5E%20%25PATH%25.bat", File),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    for (count, link) in ["#turned", "#pushed", "#quoted"].iter().enumerate() {
        page.click(link);
        browser.until(&format!(
            "S.downloads.length === {} && S.downloads[0].state === 'dangerous'",
            count + 1
        ));
        keep(&browser);
        browser.until("S.downloads[0].state === 'done'");
    }
    for name in names(&profile.downloads()) {
        assert!(!name.contains('\u{202e}') && !name.contains("  "), "{name}");
        let extension = Path::new(&name).extension().unwrap();
        assert!(
            ["exe", "scr", "bat"]
                .iter()
                .any(|known| extension == *known)
        );
    }
    assert_eq!(names(&profile.downloads()).len(), 3);
    browser.close();
}

#[test]
fn a_missing_sandbox_starts_nothing() {
    let system = std::env::var_os("SystemRoot").unwrap();
    if Path::new(&system)
        .join("System32\\WindowsSandbox.exe")
        .exists()
    {
        // The test would open a real one.
        return;
    }
    let site = Site::start(&[
        ("/a", Page("<title>A</title><a href=/setup.exe>x</a>")),
        ("/setup.exe", File),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/a")).click("a");
    browser.until("S.downloads[0]?.state === 'dangerous'");
    assert_eq!(browser.get("S.sandbox"), "missing");
    if browser.is_native() {
        browser.use_last_file("Sandbox");
        let id = browser.get("S.downloads[0].id");
        let has = |action: &str| browser.has_part(&format!("UseDownload({id}, {action})"));
        wait_until("the reason", || has("LeaveSandbox"));
        assert!(!has("OpenSandbox") && !has("Network"));
        browser.run("downloads");
    } else {
        let interface = browser.interface();
        interface.click(".file-choices .button + .button");
        interface.until(
            "document.querySelector('.file-choice') && !document.querySelector('#sandbox-network')",
        );
    }
    let id = browser.get("S.downloads[0].id");
    browser.send("open-in-sandbox", json!({ "id": id, "network": false }));
    browser.wait_for_message("sandbox-missing", "Windows Sandbox is not turned on");
    assert!(!profile.data().join("sandbox").exists());
    assert_eq!(browser.get("S.downloads[0].state"), "dangerous");
    browser.close_anyway();
}

/// The engine lets these through, and Windows opens them with a double click.
#[test]
fn what_windows_mounts_or_installs_waits_too() {
    const LINKS: &str = "<title>A</title><a id=iso href=/a.iso>x</a>\
        <a id=vhdx href=/b.vhdx>x</a><a id=app href=/c.appinstaller>x</a>";
    let site = Site::start(&[
        ("/a", Page(LINKS)),
        ("/a.iso", File),
        ("/b.vhdx", File),
        ("/c.appinstaller", File),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    for (link, count) in [("#iso", 1), ("#vhdx", 2), ("#app", 3)] {
        page.click(link);
        browser.until(&format!("S.downloads.length === {count}"));
    }
    browser.until("S.downloads.every((item) => !['running', 'paused'].includes(item.state))");
    assert_eq!(browser.get(STATES), "dangerous,dangerous,dangerous");
    assert!(names(&profile.downloads()).is_empty());

    keep(&browser);
    browser.until("S.downloads[0].state === 'done'");
    // Even then, a click in Brume does not open it.
    assert_eq!(browser.get("S.downloads[0].canHarm"), true);
    let kept = profile.downloads().join("c.appinstaller");
    let mark = fs::read_to_string(format!("{}:Zone.Identifier", kept.display())).unwrap();
    assert!(mark.contains("ZoneId=3"), "{mark}");
    browser.close_anyway();
}

/// What the user reads describes the file that is kept, whatever the site or another program does.
#[test]
fn a_described_file_is_not_replaced() {
    let site = Site::start(&[
        ("/a", Page("<title>A</title><a href=/setup.exe>x</a>")),
        ("/setup.exe", Programs(&["first", "other"])),
    ]);
    let profile = Profile::new("", json!({}));
    let waiting = profile.data().join("waiting");
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    page.click("a");
    browser.until("S.downloads[0]?.inspection?.state === 'done'");
    let described = browser.get("S.downloads[0].inspection.sha256");
    let first = names(&waiting).remove(0);
    page.click("a");
    browser.until("S.downloads.length === 2 && S.downloads[0].inspection?.state === 'done'");
    assert_eq!(fs::read_to_string(waiting.join(&first)).unwrap(), "first");
    assert_eq!(browser.get("S.downloads[1].inspection.sha256"), described);

    // The second one, changed by another program. The user reads again before a new answer.
    let mut others = names(&waiting);
    others.retain(|name| *name != first);
    fs::write(waiting.join(&others[0]), "virus").unwrap();
    let before = browser.get("S.downloads[0].inspection.sha256");
    keep(&browser);
    browser.wait_for_message("file-changed", "This file has changed");
    browser.until(&format!(
        "S.downloads[0].inspection.sha256 && S.downloads[0].inspection.sha256 !== {before}"
    ));
    assert!(names(&profile.downloads()).is_empty());
    keep(&browser);
    browser.until("S.downloads[0].state === 'done'");
    let kept = profile.downloads().join("setup (1).exe");
    assert_eq!(fs::read_to_string(kept).unwrap(), "virus");
    browser.close_anyway();
}

#[test]
fn an_answer_waits_for_the_description() {
    let site = Site::start(&[
        ("/a", Page("<title>A</title><a href=/setup.exe>x</a>")),
        ("/setup.exe", File),
    ]);
    let profile = Profile::new("", json!({}));
    let waiting = profile.data().join("waiting");
    let browser = profile.start();
    browser.open(&site.url("/a")).click("a");
    browser.until("S.downloads[0]?.inspection?.state === 'done'");

    // Another program puts a file there that takes longer to read.
    let file = waiting.join(&names(&waiting)[0]);
    let file = fs::File::options().write(true).open(file).unwrap();
    file.set_len(1 << 30).unwrap();
    drop(file);
    keep(&browser);
    browser.until("S.downloads[0].isMoving");
    browser.until("S.downloads[0].inspection.state === 'running' && !S.downloads[0].isMoving");
    let is_waiting = if browser.is_native() {
        let id = browser.get("S.downloads[0].id");
        let button = browser.part(&format!("UseDownload({id}, Keep)"));
        button.expect("the button")["enabled"] == false
    } else {
        let button = "document.querySelector('.is-decision .button').disabled";
        browser.interface().eval(button) == true
    };
    assert!(is_waiting);
    answer(&browser, "keep");
    browser.until("S.downloads[0].inspection.state === 'done'");
    thread::sleep(Duration::from_millis(500));
    assert_eq!(browser.get(STATES), "dangerous");
    assert!(names(&profile.downloads()).is_empty());

    keep(&browser);
    browser.until(&format!("{STATES} === 'done'"));
    assert_eq!(names(&profile.downloads()), ["setup.exe"]);
    browser.close();
}

#[test]
fn a_kept_program_has_no_tick() {
    const LINKS: &str =
        "<title>A</title><a id=exe href=/setup.exe>x</a><a id=bin href=/data.bin>x</a>";
    let site = Site::start(&[
        ("/a", Page(LINKS)),
        ("/setup.exe", File),
        ("/data.bin", File),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    page.click("#exe");
    browser.until(&format!("{STATES} === 'dangerous'"));
    keep(&browser);
    browser.until(&format!("{STATES} === 'done'"));
    page.click("#bin");
    browser.until(&format!("{STATES} === 'done,done'"));
    if browser.is_native() {
        // `native/src/downloads.rs` looks at its icon.
        return browser.close();
    }
    let icons = "[...document.querySelectorAll('.download > .icon')].map((icon) => icon.innerHTML)";
    let interface = browser.interface();
    interface.until(&format!("{icons}.length === 2"));
    let icons = interface.eval(icons);
    assert_ne!(icons[0], icons[1]);
    browser.close();
}

#[test]
fn without_the_isolation_a_program_arrives_and_is_still_not_started() {
    let site = Site::start(&[
        (
            "/a",
            Page("<title>A</title><a id=exe href=/setup.exe>x</a><a id=msi href=/other.msi>x</a>"),
        ),
        ("/setup.exe", File),
        ("/other.msi", File),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    page.click("#exe");
    browser.until(&format!("{STATES} === 'dangerous'"));
    // The file that waits for an answer still waits.
    browser.set("isolateFiles", json!(false));
    page.click("#msi");
    browser.until("S.downloads.some((item) => item.name === 'other.msi' && item.state === 'done')");
    let of = |name: &str, what: &str| {
        browser.get(&format!(
            "S.downloads.find((item) => item.name === '{name}').{what}"
        ))
    };
    assert_eq!(of("setup.exe", "state"), json!("dangerous"));
    // It is still a program: its button shows the folder, and its details say who made it.
    assert_eq!(of("other.msi", "canHarm"), json!(true));
    browser.until(
        "S.downloads.find((item) => item.name === 'other.msi').inspection?.state === 'done'",
    );
    let path = profile.downloads().join("other.msi");
    let mark = fs::read_to_string(format!("{}:Zone.Identifier", path.display())).unwrap();
    assert!(
        mark.contains("ZoneId=3") && !mark.contains("http"),
        "{mark}"
    );
    // Brume asks before it leaves, since a file still waits. That one goes away.
    browser.close_anyway();
    assert_eq!(names(&profile.downloads()), ["other.msi"]);
}
