//! Sites that want a password before showing a page.

use std::{fs, thread, time::Duration};

use serde_json::{Value, json};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN, VK_TAB};

use crate::{
    harness::{
        Browser, free_port,
        profile::{Profile, holders_of},
        wait_until,
    },
    proxy::Proxy,
    server::{Answer::*, PASSWORD, REALM, Site, USER},
};

const INSIDE: &str = "<title>Inside</title>";
const REFUSAL: &str = "<title>Refusal</title>";
const ASKS: &str = "S.question?.kind === 'sign-in'";
/// The window takes the keyboard from the page a little after the field is drawn.
const HAS_KEYBOARD: &str = "document.hasFocus() && document.activeElement.name === 'user'";

/// Counts the questions received by the interface, even those that do not stay. Only the page of the interface can be heard all
/// the time.
fn count_questions(browser: &Browser) {
    browser.interface().eval(
        "window.questions = new Set();
         chrome.webview.addEventListener('message', ({ data }) => {
           if (data.part === 'question' && data.value) questions.add(data.value.id);
         })",
    );
}

/// Opens an address that must ask for a password, and returns the question.
#[track_caller]
fn ask(browser: &Browser, address: &str) -> Value {
    browser.send("navigate", json!({ "input": address }));
    browser.until(ASKS);
    browser.get("S.question")
}

/// Answers the question with the keyboard only.
#[track_caller]
fn sign_in(browser: &Browser, password: &str, effect: &str) {
    if browser.is_native() {
        wait_until("the fields", || browser.has_part("Written"));
        browser.type_keys(USER);
        browser.press(&[], VK_TAB, "true");
        browser.type_keys(password);
        return browser.press(&[], VK_RETURN, effect);
    }
    let fill = |text: &str| {
        browser.interface().type_text(text);
        browser.until(&format!("document.activeElement.value === '{text}'"));
    };
    browser.until(HAS_KEYBOARD);
    fill(USER);
    browser.press(&[], VK_TAB, "document.activeElement.name === 'password'");
    fill(password);
    browser.press(&[], VK_RETURN, effect);
}

#[track_caller]
fn cancel(browser: &Browser) {
    if browser.is_native() {
        wait_until("the fields", || browser.has_part("Written"));
    } else {
        browser.until(HAS_KEYBOARD);
    }
    browser.press(&[], VK_ESCAPE, "!S.question");
}

/// What the question says on the screen.
fn shown(browser: &Browser) -> String {
    if browser.is_native() {
        wait_until("the question", || browser.has_part("Question"));
        return browser.names_of("Question").join("\n");
    }
    let text = browser.get("document.querySelector('[role=dialog]').innerText");
    text.to_string()
}

#[test]
fn a_locked_page_opens_with_its_password() {
    const WRONG: &str = "candle-1789-wick";
    let site = Site::start(&[
        ("/locked", Locked(INSIDE, REFUSAL)),
        ("/other", Locked(INSIDE, REFUSAL)),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let question = ask(&browser, &site.url("/locked"));
    assert_eq!(question["origin"], site.url(""));
    assert_eq!(question["refused"], false);
    let text = shown(&browser);
    assert!(text.contains(&site.url("")), "{text}");
    // This text is written by the site.
    assert!(!browser.get("JSON.stringify(S)").to_string().contains(REALM));
    assert!(!text.contains(REALM));
    let fields = "[...document.querySelectorAll('[role=dialog] input')]";
    if !browser.is_native() {
        assert_eq!(
            browser.get(&format!("{fields}.map((f) => f.type + f.autocomplete)")),
            json!(["textoff", "passwordoff"])
        );
    }

    sign_in(&browser, WRONG, "S.question?.refused");
    wait_until("the reason", || {
        shown(&browser).contains("Incorrect user name or password")
    });
    // The next answer would not be right after the letters of the first one.
    if !browser.is_native() {
        assert_eq!(
            browser.get(&format!("{fields}.map((field) => field.value)")),
            json!(["", ""])
        );
    }
    sign_in(&browser, PASSWORD, "S.page.title === 'Inside'");
    assert_eq!(browser.get("S.question"), json!(null));
    // The engine gives it again to the same site.
    browser.open(&site.url("/other"));
    assert_eq!(browser.get("S.page.title"), "Inside");

    let known = if browser.is_native() {
        browser.get("JSON.stringify(S)").to_string()
    } else {
        browser.get("JSON.stringify([S, V])").to_string()
    };
    browser.kill();
    let output = fs::read_to_string(profile.output()).unwrap();
    for password in [WRONG, PASSWORD] {
        assert!(!known.contains(password) && !output.contains(password));
        assert_eq!(holders_of(&profile.data(), password), [""; 0]);
    }
}

#[test]
fn a_page_cannot_insist_after_a_cancel() {
    const TRAP: &str = "<title>Trap</title><script>
        setTimeout(() => location.replace('/trap?' + Math.random()), 50)</script>";
    let site = Site::start(&[
        ("/trap", Locked(INSIDE, TRAP)),
        ("/calm", Locked(INSIDE, REFUSAL)),
        ("/empty", Locked(INSIDE, "")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--web"]);
    count_questions(&browser);
    ask(&browser, &site.url("/trap"));
    cancel(&browser);
    wait_until("the page loads itself again", || {
        let requests = site.requests();
        let again = requests
            .iter()
            .filter(|request| request.path.starts_with("/trap?"));
        again.count() > 6
    });
    assert_eq!(browser.get("questions.size"), 1);

    ask(&browser, &site.url("/calm"));
    cancel(&browser);
    browser.until("S.page.title === 'Refusal' && !S.page.loading");
    // The user can change their mind.
    browser.run("reload");
    browser.until(ASKS);
    cancel(&browser);
    browser.until("S.page.title === 'Refusal' && !S.page.loading");

    ask(&browser, &site.url("/empty#part"));
    cancel(&browser);
    assert_eq!(
        browser.problem(),
        json!({ "kind": "load", "error": "sign-in" })
    );
    browser.close();
}

#[test]
fn only_the_page_itself_may_ask() {
    let site = Site::start(&[
        ("/locked", Locked(INSIDE, REFUSAL)),
        (
            "/foreign",
            Page(
                "<title>F</title><body><script>
                const other = location.origin.replace('127.0.0.1', 'localhost') + '/locked';
                const frame = document.createElement('iframe');
                frame.onload = () => { document.title = 'loaded' };
                frame.src = other + '?frame';
                document.body.append(frame);
                new Image().src = other + '?image';
                </script>",
            ),
        ),
        ("/later", Silence),
        ("/refused", Page("")),
        (
            "/frame",
            Page(
                "<script>
                setTimeout(() => fetch('/locked').then(() => fetch('/refused')), 1500)
                </script>",
            ),
        ),
        (
            "/leaving",
            Page(
                "<title>L</title><body><script>
                const other = location.origin.replace('127.0.0.1', 'localhost');
                const frame = document.createElement('iframe');
                frame.src = other + '/frame';
                document.body.append(frame);
                setTimeout(() => { location.href = other + '/later' }, 800);
                </script>",
            ),
        ),
        (
            "/own",
            Page(
                "<title>O</title><script>
                const parts = [1, 2, 3].map((part) => fetch('/locked?' + part));
                Promise.all(parts).then((all) => {
                  document.title = all.map((answer) => answer.status).join();
                });
                </script>",
            ),
        ),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--web"]);
    count_questions(&browser);
    browser.open(&site.url("/foreign"));
    browser.until("S.page.title === 'loaded'");
    let parts = ["/locked?frame", "/locked?image"];
    wait_until("both parts are asked", || {
        site.asked("localhost", &parts) == parts
    });
    // Not even while the page is being left for the site of the frame.
    browser.open(&site.url("/leaving"));
    wait_until("the page is being left", || site.count("/later") == 1);
    wait_until("the frame gets the refusal", || site.count("/refused") == 1);
    assert_eq!(browser.get("questions.size"), 0);

    let question = ask(&browser, &site.url("/own"));
    assert_eq!(question["origin"], site.url(""));
    wait_until("every part is asked", || {
        site.asked("127.0.0.1", &["/locked?1", "/locked?2", "/locked?3"])
            .len()
            == 3
    });
    sign_in(&browser, PASSWORD, "S.page.title === '200,200,200'");
    assert_eq!(browser.get("questions.size"), 1);
    browser.close();
}

#[test]
fn a_question_stays_with_its_tab() {
    let site = Site::start(&[
        ("/a", Page("<title>A</title>")),
        ("/locked", Locked(INSIDE, REFUSAL)),
    ]);
    // The user gave the password to the first one, which asks nothing any more.
    let other = Site::start(&[
        ("/a", Page("<title>A</title>")),
        ("/locked", Locked(INSIDE, REFUSAL)),
        (
            "/part",
            Page("<title>P</title><script>setTimeout(() => fetch('/locked'), 300)</script>"),
        ),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/a"));
    browser.run("new-tab");
    let question = ask(&browser, &site.url("/locked"));
    let user = "document.querySelector('[role=dialog] input').value";
    if browser.is_native() {
        wait_until("the fields", || browser.has_part("Written"));
        browser.type_keys("ada");
    } else {
        browser.interface().type_text("ada");
        browser.until(&format!("{user} === 'ada'"));
    }
    let [first, second] = [0, 1].map(|index| browser.get(&format!("S.tabs.list[{index}].id")));

    // The other tab is one click away, and works.
    let choose = |id: &Value| {
        if browser.is_native() {
            browser.click_on_part(&format!("Tab({id})"));
        } else {
            browser.interface().click(&format!("[data-tab=\"{id}\"]"));
        }
    };
    choose(&first);
    browser.until(&format!("S.tabs.active === {first} && !S.question"));
    assert_eq!(
        browser.get("S.tabs.list.map((tab) => tab.asking)"),
        json!([false, true])
    );
    assert_eq!(page.eval("document.title"), "A");
    if browser.is_native() {
        assert!(!browser.has_part("Question"));
        let tab = browser.part(&format!("Tab({second})")).unwrap();
        let name = tab["name"].as_str().unwrap();
        assert!(name.ends_with("waiting for an answer"), "{name}");
    } else {
        browser.until("!document.querySelector('[role=dialog]')");
    }
    choose(&second);
    browser.until(ASKS);
    assert_eq!(browser.get("S.question"), question);
    if browser.is_native() {
        // What was typed is still there: only the password is missing.
        wait_until("the fields", || browser.has_part("Written"));
        browser.press(&[], VK_TAB, "true");
        browser.type_keys(PASSWORD);
        browser.press(&[], VK_RETURN, "S.page.title === 'Inside'");
    } else {
        assert_eq!(browser.get(user), "ada");
    }

    // Opening another page is an answer, whether it comes from the user or from the page.
    browser.open(&site.url("/a"));
    assert_eq!(browser.get("S.question"), json!(null));
    let page = browser.open(&other.url("/part"));
    browser.until(ASKS);
    page.eval("location.href = '/a'");
    browser.until("S.page.title === 'A' && !S.question");
    ask(&browser, &other.url("/locked"));
    browser.run("close-tab");
    browser.until("S.tabs.list.length === 1 && !S.question && S.page.title === 'A'");
    browser.close();
}

#[test]
fn a_password_can_go_through_the_proxy() {
    let site = Site::start(&[("/locked", Locked(INSIDE, REFUSAL))]);
    let proxy = Proxy::start(&[("nas.test", 80, site.address())]);
    let mut settings = proxy.settings();
    settings["httpsOnly"] = json!(false);
    let profile = Profile::new("", settings);
    let browser = profile.start();
    let question = ask(&browser, "http://nas.test/locked");
    assert_eq!(question["origin"], "http://nas.test");
    let text = shown(&browser);
    assert!(text.contains("not encrypted"), "{text}");
    sign_in(&browser, PASSWORD, "S.page.title === 'Inside'");
    browser.close();
}

#[test]
fn an_address_can_hold_a_password() {
    let site = Site::start(&[
        ("/locked", Locked(INSIDE, REFUSAL)),
        ("/other", Locked("<title>Other</title>", REFUSAL)),
        ("/moved", Redirect("/locked")),
        (
            "/links",
            Page("<title>L</title><a id=link href=/other>x</a>"),
        ),
    ]);
    let open = |browser: &Browser, credentials: &str, path: &str| {
        let address = site.url(path).replace("//", &format!("//{credentials}@"));
        browser.send("navigate", json!({ "input": address }));
    };
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--web"]);
    count_questions(&browser);
    open(&browser, &format!("{USER}:{PASSWORD}"), "/moved");
    browser.until("S.page.title === 'Inside' && !S.page.loading");
    assert_eq!(browser.get("questions.size"), 0);
    assert_eq!(browser.get("S.page.url"), site.url("/locked"));
    browser.close();

    // What the user types replaces what the address held, even in a link.
    for (name, password) in [("bob", ""), ("bob", "wrong")] {
        for is_link in [false, true] {
            let browser = profile.start();
            if is_link {
                let page = browser.open(&site.url("/links"));
                page.eval(&format!(
                    "link.username = '{name}'; link.password = '{password}'"
                ));
                page.click("#link");
            } else {
                open(&browser, &format!("{name}:{password}"), "/other");
            }
            browser.until(ASKS);
            assert_eq!(browser.get("S.question.refused"), !password.is_empty());
            sign_in(&browser, PASSWORD, "S.page.title === 'Other'");
            browser.close();
        }
    }
}

#[test]
fn a_redirection_that_holds_a_password_ends() {
    let port = free_port();
    let again = format!("http://{USER}:{PASSWORD}@127.0.0.1:{port}/again");
    let site = Site::start_at(port, &[("/again", Redirect(again.leak()))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.send("navigate", json!({ "input": site.url("/again") }));
    assert_eq!(browser.problem()["error"], "too-many-redirects");
    let count = site.count("/again");
    thread::sleep(Duration::from_millis(500));
    assert_eq!(site.count("/again"), count);
    browser.close();
}

#[test]
fn a_typed_password_is_not_searched() {
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let input = format!("ftp://{USER}:{PASSWORD}@nas.test/");
    browser.send("navigate", json!({ "input": input }));
    browser.wait_for_message("password-kept", "Nothing was searched");
    assert_eq!(
        browser.get("[S.page.kind, S.page.loading]"),
        json!(["new-tab", false])
    );
    browser.close();
}

#[test]
fn a_page_that_stays_can_ask_for_its_password() {
    // The page asks while the user is leaving it.
    const LATE: &str = "<title>A</title><script>
        const ask = async () => { document.title = (await fetch('/locked')).status };
        addEventListener('beforeunload', () => setTimeout(ask, 1000));
        </script>";
    let site = Site::start(&[
        ("/a", Page(LATE)),
        ("/locked", Locked(INSIDE, REFUSAL)),
        ("/file.txt", HeldFile),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/a"));
    browser.post("navigate", json!({ "input": site.url("/file.txt") }));
    wait_until("the page is asked", || site.count("/locked") == 1);
    assert_eq!(site.count("/file.txt"), 1);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(browser.get("S.question"), Value::Null);
    site.mend(true);
    browser.until(ASKS);
    sign_in(&browser, PASSWORD, "S.page.title === '200'");
    browser.until("S.downloads[0].state === 'done'");
    browser.close();
}
