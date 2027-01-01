//! A page that opens a window to be mistaken for the site that it names, or for Windows.

use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{Answer::*, Site},
};

/// Opens the address that follows `?` in a new window, then draws a red page in it before the answer comes.
const FORGER: &str = "<title>Forger</title><button id=open onclick=\"forge()\">x</button><script>
    const red = '<title>Bank</title><style>html{background:#f00}</style><h1>Password?</h1>';
    const ways = {
      '#tree': (other) => { other.document.documentElement.innerHTML = red; },
      '#write': (other) => { other.document.write(red); other.document.close(); },
      '#fragment': (other) => { ways['#tree'](other); other.location.hash = 'bank'; },
      '#history': (other) => { ways['#write'](other); other.history.pushState(0, '', location.href); },
      '#script': (other) => { other.location = `javascript:${JSON.stringify(red)}`; },
    };
    function forge() {
      const other = window.open(decodeURIComponent(location.search.slice(1)));
      const draw = () => {
        try { ways[location.hash](other); document.title = 'drawn'; } catch (error) { document.title = error.name; }
      };
      draw();
      setTimeout(draw, 300);
    }
    </script>";

const RED: [u8; 3] = [255, 0, 0];

fn is_red(browser: &Browser) -> bool {
    browser.color(0.6, 0.6) == RED
}

#[test]
fn a_window_that_waits_never_shows_another_page_under_its_address() {
    let bank = Site::start(&[
        ("/silent", Silence),
        ("/nothing", Reply("204 No Content", "")),
        ("/file", File),
        ("/cut", HangUp),
    ]);
    let site = Site::start(&[
        ("/forger", Page(FORGER)),
        (
            "/red",
            Page("<title>Red</title><style>html{background:#f00}</style>"),
        ),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    // Otherwise a page that is shown would not be seen here.
    browser.open(&site.url("/red"));
    wait_until("the red page", || is_red(&browser));
    let mut forged = Vec::new();
    for path in ["/silent", "/nothing", "/file", "/cut"] {
        for way in ["#tree", "#write", "#fragment", "#history", "#script"] {
            let target = bank.url_of("bank.localhost", path);
            let page = browser.open_tab(&site.url(&format!("/forger?{target}{way}")));
            page.click("#open");
            for _ in 0..4 {
                thread::sleep(Duration::from_millis(250));
                let (before, red) = (browser.get("S.page.url"), is_red(&browser));
                let after = browser.get("[S.page.url, S.page.connection, S.page.problem?.kind]");
                if red
                    && before == after[0]
                    && before.as_str().unwrap().contains("bank.localhost:")
                    && !before.as_str().unwrap().contains("/forger")
                {
                    forged.push(format!("{path}{way}: {after}"));
                }
            }
            println!(
                "{path}{way}: {} red {}",
                browser.get("[S.page.url.slice(0, 40), S.page.connection, S.page.title]"),
                is_red(&browser)
            );
        }
    }
    browser.close();
    assert_eq!(forged, [""; 0]);
}

/// Opens a window for the address that follows `?`, then speaks from it before the answer comes.
const SPEAKER: &str = "<title>Speaker</title><button id=open onclick=\"
    const other = window.open(decodeURIComponent(location.search.slice(1)));
    setTimeout(() => { try { other[location.hash.slice(1)]('Your password?'); } catch (error) { document.title = error.name; } }, 400);
    \">x</button>";

#[test]
fn a_window_that_waits_does_not_speak_for_its_address() {
    let bank = Site::start(&[("/silent", Silence)]);
    let site = Site::start(&[("/speaker", Page(SPEAKER))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    // From a window without an address, the same words are shown: otherwise the silence of the others would prove nothing.
    let page = browser.open(&site.url("/speaker?about:blank#alert"));
    page.click("#open");
    browser.until("S.question?.dialog === 'alert'");
    println!(
        "without an address: {}",
        browser.get("[S.page.url, S.question.origin]")
    );
    let id = browser.get("S.question.id");
    browser.send(
        "answer-dialog",
        json!({ "id": id, "accept": true, "text": "", "silence": false }),
    );
    let mut lies = Vec::new();
    for way in ["#prompt", "#alert", "#confirm"] {
        let target = bank.url_of("bank.localhost", "/silent");
        let page = browser.open_tab(&site.url(&format!("/speaker?{target}{way}")));
        page.click("#open");
        browser.until("S.page.url.includes('bank.localhost') && !S.page.url.includes('/speaker')");
        thread::sleep(Duration::from_millis(1200));
        let shown = browser.get("[S.page.url, S.question?.dialog, S.question?.origin, S.question?.message, document.querySelector('[role=dialog]')?.innerText]");
        println!(
            "{way}: {shown}, the page says {}",
            page.eval("document.title")
        );
        if !shown[1].is_null()
            && !shown[2]
                .as_str()
                .unwrap_or_default()
                .starts_with("http://127.0.0.1")
        {
            lies.push(shown.to_string());
        }
        if !shown[1].is_null() {
            let id = browser.get("S.question.id");
            browser.send(
                "answer-dialog",
                json!({ "id": id, "accept": false, "text": "", "silence": false }),
            );
        }
    }
    browser.close();
    assert_eq!(lies, [""; 0]);
}

#[test]
fn a_page_draws_nothing_outside_the_window() {
    const FLOAT: &str = "<title>Float</title><button id=go>x</button><script>
        go.onclick = async () => {
          if (!window.documentPictureInPicture) { document.title = 'absent'; return; }
          try {
            const small = await documentPictureInPicture.requestWindow({ width: 700, height: 500 });
            small.document.body.innerHTML = '<h1>Windows needs your password</h1>';
            document.title = 'floats';
          } catch (error) { document.title = error.name; }
        };
        </script>";
    let site = Site::start(&[("/", Page(FLOAT))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let before = browser.windows_of_the_engine();
    let page = browser.open(&site.url("/"));
    page.click("#go");
    page.until("document.title !== 'Float'");
    thread::sleep(Duration::from_secs(1));
    // Brume makes a tab of it, with its own address, instead of a window that floats above everything.
    let shown = browser.get("[S.page.url, S.page.connection, S.tabs.list.length]");
    let after = browser.windows_of_the_engine();
    println!(
        "{}: {shown}, windows of the engine {before} then {after}",
        page.eval("document.title")
    );
    assert_eq!(after, before);
    assert!(!shown[0].as_str().unwrap().starts_with("http"), "{shown}");
    browser.close();
}
