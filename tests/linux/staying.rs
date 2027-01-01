//! A site that the user chose still knows them after Brume has closed, and nothing of the others is ever on the disk.

use std::{thread, time::Duration};

use serde_json::{Value, json};

use crate::{
    desk::{Desk, GESTURE},
    harness::{wait_for, wait_until},
    server::{Answer, Site},
};

/// One cookie that ends with the browser and that no script can read, and one with a date.
const COOKIES: &str = "Set-Cookie: session=keptsecret; HttpOnly; SameSite=Lax\r\n\
    Set-Cookie: user=keptname; Max-Age=999999\r\n";
const OTHERS: &str = "Set-Cookie: session=strangesecret; HttpOnly\r\n\
    Set-Cookie: user=strangename; Max-Age=999999\r\n";
const LOGIN: &str = "<title>Login</title><form action='/home'>
    <input type='password' name='word' autofocus><button>Sign in</button></form>";
/// Signs in by itself the second time that it is opened: a key would cut a bubble from its site.
const DOOR: &str = "<title>Door</title>door<script>
    fetch('/turn').then((answer) => answer.text()).then((turn) => {
      if (turn === 'second') location = '/home';
    })</script>";
const HOME: &str = "<title>Home</title>home<script>
    localStorage.setItem('mark', 'strangestorage'); fetch('/seen')</script>";

fn site() -> Site {
    Site::start(&[
        ("/login", Answer::Page(LOGIN)),
        ("/home", Answer::Headed("", COOKIES, HOME)),
        ("/other", Answer::Headed("", OTHERS, HOME)),
        ("/door", Answer::Page(DOOR)),
        ("/turn", Answer::Programs(&["first", "second"])),
        ("/look", Answer::Page("<title>Look</title>look")),
        ("/seen", Answer::Page("seen")),
    ])
}

/// What the site receives when the user comes back.
fn known(site: &Site, path: &str) -> String {
    let request = wait_for("the page of the next start", || {
        site.requests()
            .into_iter()
            .rev()
            .find(|one| one.path == path)
    });
    request.cookies.unwrap_or_default()
}

fn knows_all(cookies: &str) -> bool {
    cookies.contains("session=keptsecret") && cookies.contains("user=keptname")
}

fn sites(desk: &Desk) -> Value {
    desk.settings()["keptSites"].clone()
}

#[test]
fn a_chosen_site_still_knows_the_user_after_two_ends_and_a_sudden_stop() {
    for interface in ["--web", "--native"] {
        let site = site();
        let options = [interface, "--steered"];
        let login = site.url_of("localhost", "/login");
        let mut desk = Desk::start_with_keyring(&options, &json!({}), &login);
        wait_until("the page", || site.count("/login") > 0);
        wait_until("the keyring", || {
            desk.state()["settings"]["canKeep"] == true
        });
        thread::sleep(GESTURE);
        desk.write("a long secret");
        assert_eq!(desk.state()["offer"], Value::Null);
        desk.key("Return");
        wait_until("the user is signed in", || site.count("/seen") > 0);
        let offer = wait_for("the question", || {
            Some(desk.state()["offer"].clone()).filter(|offer| !offer.is_null())
        });
        assert_eq!(offer["kind"], "stay");
        assert_eq!(offer["site"], "localhost");
        assert!(!desk.has("cookies.bin"), "nobody has agreed yet");
        desk.run(json!({ "cmd": "answer-offer", "offer": "stay", "accepts": true }));
        wait_until("the site is chosen", || {
            sites(&desk) == json!(["localhost"])
        });
        wait_until("the cookies are written", || desk.has("cookies.bin"));

        // Another site, in the same browser. Its name is not the one of the first.
        desk.run(json!({ "cmd": "navigate", "input": site.url("/other"), "newTab": true }));
        wait_until("the other site", || site.count("/seen") > 1);
        thread::sleep(Duration::from_secs(2));
        for words in [
            "keptsecret",
            "strangesecret",
            "strangename",
            "strangestorage",
        ] {
            assert_eq!(desk.holders_of(words), [""; 0], "{words}");
        }

        for turn in 0..3 {
            site.forget();
            let look = site.url_of("localhost", "/look");
            if turn < 2 {
                desk.start_again(&look);
            } else {
                desk.start_after_a_sudden_stop(&look);
            }
            let cookies = known(&site, "/look");
            assert!(knows_all(&cookies), "{interface}, turn {turn}: {cookies}");
            thread::sleep(GESTURE);
            for words in [
                "keptsecret",
                "strangesecret",
                "strangename",
                "strangestorage",
            ] {
                assert_eq!(desk.holders_of(words), [""; 0], "{words}, turn {turn}");
            }
        }
        // The other one has forgotten everything.
        desk.run(json!({ "cmd": "navigate", "input": site.url("/seen"), "newTab": true }));
        assert_eq!(known(&site, "/seen"), "");
    }
}

#[test]
fn a_cookie_that_changes_is_written_before_any_end() {
    let site = site();
    let settings = json!({ "keptSites": ["localhost"] });
    let home = site.url_of("localhost", "/home");
    let mut desk = Desk::start_with_keyring(&["--steered"], &settings, &home);
    wait_until("the cookies are written", || desk.has("cookies.bin"));
    thread::sleep(GESTURE);
    desk.start_after_a_sudden_stop(&site.url_of("localhost", "/look"));
    let cookies = known(&site, "/look");
    assert!(knows_all(&cookies), "{cookies}");
}

#[test]
fn a_site_taken_out_of_the_list_loses_its_cookies_at_once() {
    let site = site();
    let settings = json!({ "keptSites": ["localhost"] });
    let home = site.url_of("localhost", "/home");
    let mut desk = Desk::start_with_keyring(&["--steered"], &settings, &home);
    wait_until("the cookies are written", || desk.has("cookies.bin"));
    desk.run(json!({ "cmd": "set-site", "site": "localhost", "list": "kept", "included": false }));
    wait_until("the file is gone", || !desk.has("cookies.bin"));
    desk.start_after_a_sudden_stop(&site.url_of("localhost", "/look"));
    assert_eq!(known(&site, "/look"), "");
}

/// Brume was closed when the list changed, or stopped before it could change the file.
#[test]
fn what_is_kept_follows_a_list_that_changed_without_brume() {
    let site = site();
    let settings = json!({ "keptSites": ["localhost"] });
    let home = site.url_of("localhost", "/home");
    for (is_locked, kept) in [(false, json!(["other.test"])), (true, json!([]))] {
        let mut desk = Desk::start_with_keyring(&["--steered"], &settings, &home);
        wait_until("the cookies are written", || desk.has("cookies.bin"));
        let mut settings = desk.settings();
        settings["keptSites"] = kept;
        desk.store("settings.json", &settings.to_string());
        desk.lock_keyring(is_locked);
        site.forget();
        desk.start_after_a_sudden_stop(&site.url_of("localhost", "/look"));
        assert_eq!(known(&site, "/look"), "", "{is_locked}");
        wait_until("the file is gone", || !desk.has("cookies.bin"));
    }
}

/// Neither a site behind the veil nor a bubble, even for a site of the list.
#[test]
fn a_veiled_site_and_a_bubble_leave_nothing() {
    let site = site();
    let home = site.url_of("localhost", "/home");
    let settings = json!({ "keptSites": ["localhost"], "veiledSites": ["localhost"] });
    let desk = Desk::start_with_keyring(&["--steered"], &settings, &home);
    wait_until("the page", || site.count("/seen") > 0);
    thread::sleep(GESTURE);
    assert!(!desk.has("cookies.bin"), "behind the veil");
    drop(desk);

    let site = self::site();
    let settings = json!({ "keptSites": ["localhost"] });
    let door = site.url_of("localhost", "/door");
    let desk = Desk::start_with_keyring(&["--steered"], &settings, &door);
    wait_until("the keyring", || {
        desk.state()["settings"]["canKeep"] == true
    });
    wait_until("the page", || site.count("/door") > 0);
    thread::sleep(GESTURE);
    desk.key("ctrl+shift+b");
    wait_until("the user is signed in there", || site.count("/seen") > 0);
    thread::sleep(Duration::from_secs(2));
    assert!(!desk.has("cookies.bin"), "in a bubble");
}

/// The proxy of Mullvad starts the engine again: its cookies were only in its memory.
#[test]
fn an_engine_that_starts_again_still_knows_the_user() {
    let site = site();
    let settings = json!({ "keptSites": ["localhost"] });
    let home = site.url_of("localhost", "/home");
    let desk = Desk::start_with_keyring(&["--steered"], &settings, &home);
    wait_until("the cookies are written", || desk.has("cookies.bin"));
    let set = |is_on: bool| desk.run(json!({ "cmd": "set", "change": { "mullvad": is_on } }));
    set(true);
    wait_until("the other engine", || {
        desk.state()["settings"]["mullvad"] == true
    });
    thread::sleep(GESTURE);
    site.forget();
    set(false);
    let cookies = known(&site, "/home");
    assert!(knows_all(&cookies), "{cookies}");
    thread::sleep(GESTURE);
    assert!(desk.has("cookies.bin"));
}

/// What was written waits for the next session where the keyring is open.
#[test]
fn a_closed_keyring_changes_nothing_and_is_not_opened() {
    let site = site();
    let settings = json!({ "keptSites": ["localhost"] });
    let look = site.url_of("localhost", "/look");
    let home = site.url_of("localhost", "/home");
    let mut desk = Desk::start_with_keyring(&["--steered"], &settings, &home);
    wait_until("the cookies are written", || desk.has("cookies.bin"));
    desk.lock_keyring(true);
    site.forget();
    desk.start_again(&look);
    assert_eq!(known(&site, "/look"), "");
    thread::sleep(Duration::from_secs(4));
    assert_eq!(desk.state()["settings"]["canKeep"], false);
    assert_eq!(desk.windows(), 1, "nothing is asked");
    desk.lock_keyring(false);
    site.forget();
    desk.start_again(&look);
    let cookies = known(&site, "/look");
    assert!(knows_all(&cookies), "{cookies}");
}

/// There is no keyring.
#[test]
fn without_a_safe_place_nothing_is_written_nor_offered() {
    let site = site();
    let settings = json!({ "keptSites": ["localhost"] });
    let login = site.url_of("localhost", "/login");
    let desk = Desk::start_with(&["--steered"], &settings, &login);
    wait_until("the page", || site.count("/login") > 0);
    thread::sleep(GESTURE);
    desk.write("a long secret");
    desk.key("Return");
    wait_until("the user is signed in", || site.count("/seen") > 0);
    thread::sleep(Duration::from_secs(4));
    let state = desk.state();
    assert_eq!(state["settings"]["canKeep"], false);
    assert_eq!(state["offer"], Value::Null);
    for file in ["cookies.bin", "session.bin"] {
        assert!(!desk.has(file), "{file}");
    }
}
