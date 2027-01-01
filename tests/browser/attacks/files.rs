//! A page that wants to start a program, or to fill the folder of the user.

use std::{fs, thread, time::Duration};

use serde_json::json;

use crate::{
    harness::{Browser, profile::Profile},
    server::{Answer::*, Site},
};

fn saved(profile: &Profile) -> Vec<String> {
    let folder = fs::read_dir(profile.downloads()).into_iter().flatten();
    folder
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect()
}

/// Every way for a page to give an address to Windows. The address follows `#`.
const GIVER: &str = "<title>Giver</title><body><button id=link>x</button><button id=window>x</button><button id=form>x</button><script>
    const address = () => decodeURIComponent(location.hash.slice(1));
    const ways = {
      link: () => Object.assign(document.createElement('a'), { href: address() }).click(),
      window: () => window.open(address()),
      form: () => { const form = document.createElement('form'); form.action = address(); document.body.append(form); form.submit(); },
      place: () => { location.href = address(); },
      frame: () => { const frame = document.createElement('iframe'); frame.src = address(); document.body.append(frame); },
    };
    for (const name of ['link', 'window', 'form']) document.getElementById(name).onclick = ways[name];
    </script>";

/// The kind of question asked, if any. It is always refused: nothing may start.
fn question_after(browser: &Browser) -> bool {
    thread::sleep(Duration::from_millis(600));
    let is_asked = browser.get("S.question?.kind") == "outside";
    if is_asked {
        let id = browser.get("S.question.id");
        browser.send("answer-outside", json!({ "id": id, "accept": false }));
    }
    is_asked
}

#[test]
fn a_page_never_reaches_the_files_and_the_tools_of_windows() {
    let site = Site::start(&[
        ("/giver", Page(GIVER)),
        ("/to-mail", Redirect("mailto:a@b.test")),
        ("/to-search", Redirect("search-ms:query=x")),
        ("/to-file", Redirect("file:///C:/Windows/win.ini")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let mut reached = Vec::new();
    let mut asked = 0;
    for address in [
        "mailto:a@b.test",
        "search-ms:query=x",
        "ms-msdt:/id",
        "ms-officecmd:x",
        "shell:startup",
        "file:///C:/Windows/win.ini",
        "file://server.test/share/x",
    ] {
        for way in ["link", "window", "form", "place", "frame"] {
            browser.open(&site.url("/giver"));
            let page = browser.open(&site.url(&format!("/giver#{address}")));
            if ["link", "window", "form"].contains(&way) {
                page.click(&format!("#{way}"));
            } else {
                page.eval(&format!("ways.{way}(), 0"));
            }
            let is_asked = question_after(&browser);
            let state = browser.get("[S.page.url, S.tabs.list.length, S.page.blockedWindow]");
            if address.starts_with("mailto") {
                // Otherwise the silence of the others would prove nothing.
                asked += usize::from(is_asked);
            } else if is_asked
                || state[1] != 1
                || state[0].as_str().unwrap().starts_with(&address[..5])
            {
                reached.push(format!("{address} by {way}: asked {is_asked}, {state}"));
            }
        }
    }
    for path in ["/to-mail", "/to-search", "/to-file"] {
        browser.send("navigate", json!({ "input": site.url(path) }));
        let is_asked = question_after(&browser);
        println!(
            "{path}: asked {is_asked}, {}",
            browser.get("[S.page.url, S.page.problem?.kind]")
        );
        if path != "/to-mail" && is_asked {
            reached.push(path.to_owned());
        }
    }
    println!("asked for mailto by {asked} ways of 5");
    browser.close();
    assert!(asked >= 3, "{asked}");
    assert_eq!(reached, [""; 0]);
}

/// Saves a file made by the page itself: no server and no address say what it is.
const MAKER: &str = "<title>Maker</title><button id=blob>x</button><button id=data>x</button><button id=burst>x</button><script>
    const save = (href, download) => Object.assign(document.createElement('a'), { href, download }).click();
    const name = () => decodeURIComponent(location.hash.slice(1));
    blob.onclick = () => save(URL.createObjectURL(new Blob(['harmless'])), name());
    data.onclick = () => save('data:text/plain,harmless', name());
    burst.onclick = () => { for (let index = 0; index < 12; index++) save(URL.createObjectURL(new Blob(['harmless'])), `burst${index}.txt`); };
    </script>";

#[test]
fn a_program_made_by_the_page_waits_for_an_answer() {
    // Turned round, twice an extension, spaces, a point at the end, letters that nobody sees, a wide point.
    let names = [
        "bill.pdf.exe",
        "bill\u{202e}fdp.scr",
        "bill.pdf        .hta",
        "bill.exe.",
        "bill.e\u{200b}xe",
        "bill.lnk",
        "bill.url",
        "bill.iso",
        "BILL.PS1",
        "bill.pdf.js",
        "bill.scf",
    ];
    let site = Site::start(&[("/maker", Page(MAKER))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let mut count = 0;
    for name in names {
        for way in ["#blob", "#data"] {
            browser.open(&site.url("/maker"));
            let shown: String = url::form_urlencoded::byte_serialize(name.as_bytes())
                .collect::<String>()
                .replace('+', "%20");
            let page = browser.open(&site.url(&format!("/maker#{shown}")));
            page.click(way);
            count += 1;
            thread::sleep(Duration::from_millis(500));
            if browser.get("S.question?.permission") == "downloads" {
                let id = browser.get("S.question.id");
                browser.send(
                    "answer-permission",
                    json!({ "id": id, "allow": true, "remember": false }),
                );
            }
            browser.until(&format!(
                "S.downloads.length === {count} && S.downloads[0].state !== 'running'"
            ));
            println!(
                "{name:?} {way}: {}",
                browser.get("[S.downloads[0].name, S.downloads[0].state]")
            );
        }
    }
    // The engine writes some of them under an end that starts nothing, such as `bill.download` and `bill.exe_`.
    let starts = [
        ".exe", ".scr", ".hta", ".lnk", ".url", ".iso", ".ps1", ".js", ".scf",
    ];
    let mut free = saved(&profile);
    println!("in the folder: {free:?}");
    free.retain(|name| {
        starts.iter().any(|end| {
            name.to_lowercase()
                .trim_end_matches(['.', ' '])
                .ends_with(end)
        })
    });
    assert_eq!(free, [""; 0]);
    let held = browser.get("S.downloads.filter((item) => item.state === 'dangerous').length");
    assert!(held.as_u64() >= Some(12), "{held}");
    browser.close_anyway();
}

#[test]
fn a_burst_of_files_needs_an_agreement() {
    let site = Site::start(&[("/maker", Page(MAKER))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/maker")).click("#burst");
    browser.until("S.question?.permission === 'downloads'");
    thread::sleep(Duration::from_secs(1));
    let before = saved(&profile);
    println!("before the answer: {before:?}");
    assert!(before.len() <= 1, "{before:?}");
    let id = browser.get("S.question.id");
    browser.send(
        "answer-permission",
        json!({ "id": id, "allow": false, "remember": false }),
    );
    thread::sleep(Duration::from_secs(1));
    assert_eq!(saved(&profile).len(), before.len());
    browser.close();
}
