//! The page on the screen is the one that the address bar names, it speaks in its own name, and it reads nothing of what is
//! typed in the interface.

use std::{
    env, fs,
    panic::{AssertUnwindSafe, catch_unwind},
    thread,
    time::{Duration, Instant},
};

use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_CONTROL, VK_L, VK_RETURN, VK_TAB,
};

use crate::{
    harness::{Browser, keyboard::tap, profile::Profile, wait_until},
    server::{Answer, Answer::*, PASSWORD, Site, USER},
};

/// Tells what it hears, and takes the keyboard back all the time once it was asked to.
const LISTENING: &str = "<title>Listening</title><input id=field><script>
    onkeydown = event => fetch('/heard?' + event.key);
    field.oninput = () => fetch('/heard?' + field.value);
    if (location.search === '?greedy') setInterval(() => { focus(); field.blur(); field.focus(); }, 20);
    fetch('/ready');
    </script>";

fn leaked(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn is_asked(site: &Site, start: &str) -> bool {
    let requests = site.requests();
    requests
        .iter()
        .any(|request| request.path.starts_with(start))
}

fn heard(site: &Site) -> Vec<String> {
    let paths = site.requests().into_iter().map(|request| request.path);
    paths.filter(|path| path.starts_with("/heard")).collect()
}

/// For two seconds, the address bar gives the address of a page that is open.
#[track_caller]
fn check_the_name(browser: &Browser, what: &str) {
    for _ in 0..20 {
        let shown = || browser.get("S.page.url").as_str().unwrap().to_owned();
        let address = shown();
        wait_until(&format!("{what}: the page of {address}"), || {
            browser.pages_of(&address) > 0 || shown() != address
        });
        thread::sleep(Duration::from_millis(100));
    }
}

/// Each page does its best to stay, or to go elsewhere, when the user opens another address.
#[test]
fn a_page_does_not_hold_back_the_one_that_the_user_opens() {
    const WANTED: &str = "<title>Wanted</title><script>fetch('/arrived')</script>";
    // It says that it is ready first: `stop` would also hold this back.
    const START: &str = "<title>Holder</title><script>fetch('/ready').finally(() => {";
    let next = Site::start(&[("/wanted", HeldPage(WANTED)), ("/arrived", Page(""))]);
    let wanted = next.url_of("localhost", "/wanted");
    let echo = format!("setInterval(() => {{ location = '{wanted}'; stop(); }}, 20)");
    let ways = [
        (
            "/restless",
            "setInterval(() => location = '/elsewhere?' + Math.random(), 20)",
        ),
        (
            "/last-word",
            "onbeforeunload = () => { location = '/elsewhere?last' }",
        ),
        ("/stopper", "setInterval(stop, 20)"),
        (
            "/storm",
            "const { port1, port2 } = new MessageChannel();
             port1.onmessage = () => { stop(); port2.postMessage(0) };
             setTimeout(() => port2.postMessage(0), 200)",
        ),
        ("/echo", echo.as_str()),
    ];
    let page = |way: &str| Page(leaked(format!("{START}{way}}})</script>")));
    let mut answers: Vec<(&'static str, Answer)> = Vec::new();
    answers.extend(ways.map(|(path, way)| (path, page(way))));
    answers.extend([("/ready", Page("")), ("/elsewhere", Silence)]);
    let first = Site::start(&answers);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    for (path, _) in ways {
        next.mend(false);
        first.forget();
        browser.send("navigate", json!({ "input": first.url(path) }));
        wait_until(path, || first.count("/ready") > 0);
        thread::sleep(Duration::from_millis(500));
        next.forget();
        browser.send("navigate", json!({ "input": wanted }));
        wait_until(&format!("{path}: the address of the user"), || {
            next.count("/wanted") > 0
        });
        thread::sleep(Duration::from_secs(2));
        next.mend(true);
        wait_until(&format!("{path}: the page of the user"), || {
            is_asked(&next, "/arrived")
        });
        browser.until("S.page.title === 'Wanted'");
        assert_eq!(browser.get("S.page.url"), wanted.as_str(), "{path}");
        assert_eq!(
            browser.pages_of(&first.url(path)),
            0,
            "{path} is still there"
        );
    }
    browser.close();
}

#[test]
fn a_page_never_asks_in_the_name_of_the_one_that_is_coming() {
    const PLACE: &str = "navigator.geolocation.getCurrentPosition(
        () => fetch('/told?yes'), error => fetch('/told?' + error.code))";
    for (asks, kind) in [(PLACE, "permission"), ("confirm('Your code?')", "dialog")] {
        let other = Site::start(&[("/silent", Silence)]);
        let page = format!(
            "<title>Trap</title><a id=away href=/away onclick=\"setTimeout(ask, 1500)\">Away</a>
             <script>const ask = () => {{ {asks} }}</script>"
        );
        let site = Site::start(&[
            ("/", Page(leaked(page))),
            ("/away", Redirect(leaked(other.url("/silent")))),
            ("/told", Page("")),
        ]);
        let allowed = json!({ "permissions": { other.url(""): { "location": true } } });
        let profile = Profile::new("", allowed);
        let browser = profile.start();
        browser.open(&site.url("/")).click("#away");
        wait_until("the other site", || other.count("/silent") > 0);
        browser.until(&format!("S.question?.kind === '{kind}'"));
        assert_eq!(browser.get("S.question.origin"), site.url(""), "{kind}");
        assert_eq!(browser.get("S.page.url"), site.url("/"), "the address bar");
        assert!(!is_asked(&site, "/told"), "the other site was allowed");
        browser.kill();
    }
}

#[test]
fn the_address_bar_names_the_page_on_the_screen_while_another_one_is_coming() {
    let other = Site::start(&[("/", HeldPage("<title>Other</title>"))]);
    let page = format!(
        "<title>Here</title><a id=away href=/away>x</a><a id=cleaned href='{}'>x</a>",
        other.url("/?utm_source=lamp")
    );
    let site = Site::start(&[
        ("/here", Page(leaked(page))),
        ("/away", Redirect(leaked(other.url("/")))),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let here = site.url("/here");
    for link in ["#away", "#cleaned"] {
        other.mend(false);
        browser.open(&here);
        other.forget();
        browser.page(&here).click(link);
        wait_until("the other site", || is_asked(&other, "/"));
        check_the_name(&browser, link);
        assert_eq!(browser.get("S.page.url"), here.as_str(), "{link}");
        other.mend(true);
        browser.until("S.page.title === 'Other'");
        assert_eq!(browser.get("S.page.url"), other.url("/"), "{link}");
    }
    browser.open(&here);
    other.mend(false);
    browser.run("back");
    check_the_name(&browser, "the button Back");
    other.mend(true);
    browser.until("S.page.title === 'Other'");
    assert_eq!(browser.get("S.page.url"), other.url("/"));
    browser.close();
}

#[test]
fn a_page_does_not_read_the_password_that_the_user_gives() {
    const REFUSAL: &str = "<title>Refusal</title>";
    let site = Site::start(&[
        ("/", Page(LISTENING)),
        ("/ready", Page("")),
        ("/heard", Page("")),
        ("/locked", Locked("<title>Inside</title>", REFUSAL)),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/?greedy"));
    browser.send("navigate", json!({ "input": site.url("/locked") }));
    browser.until("S.question?.kind === 'sign-in'");
    if browser.is_native() {
        wait_until("the fields", || browser.has_part("Written"));
    } else {
        browser.until("document.activeElement.name === 'user'");
    }
    // Long enough for the page to take the keyboard.
    thread::sleep(Duration::from_secs(1));
    browser.type_keys(USER);
    browser.hold(&[], VK_TAB, || thread::sleep(Duration::from_millis(200)));
    browser.type_keys(PASSWORD);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(heard(&site), [""; 0], "the page has read the password");
    browser.press(&[], VK_RETURN, "S.page.title === 'Inside'");
    browser.close();
}

pub(crate) const TYPED: &str = "secret";

/// The page that hears everything, and a browser that opens it.
fn listening() -> (Site, Profile) {
    let site = Site::start(&[
        ("/", Page(LISTENING)),
        ("/ready", Page("")),
        ("/heard", Page("")),
    ]);
    (site, Profile::new("", json!({})))
}

/// Writes down what the interface sees of the keyboard, with the clock of the steps, to know where a lost letter went.
pub(crate) fn follow_the_interface(browser: &Browser) {
    let script = "(() => {
        const seen = (window.seenKeys = []);
        const note = (what) => seen.push(`${Math.round(performance.timeOrigin + performance.now())} ${what}`);
        const place = () => `${document.activeElement?.id || document.activeElement?.tagName} ${document.hasFocus()}`;
        for (const kind of ['focus', 'blur'])
            window.addEventListener(kind, ({ target }) => note(`${kind} ${target.id || 'window'}`), true);
        for (const kind of ['keydown', 'beforeinput', 'input', 'select'])
            window.addEventListener(kind, ({ key, data, target }) =>
                note(`${kind} ${key ?? data ?? ''} in ${place()}: ${target.value ?? ''}`), true);
        chrome.webview.addEventListener('message', ({ data }) => note(`message ${data.type} ${Object.keys(data.parts ?? {})}`));
    })()";
    if !browser.is_native() {
        let _ = browser.interface().try_eval(script);
    }
}

/// How many times the browser has heard a shortcut that leads to a field, in all its starts.
fn shortcuts_heard(profile: &Profile) -> usize {
    let steps = fs::read_to_string(profile.steps()).unwrap_or_default();
    steps.matches("a field is asked for").count()
}

/// Keeps the shortcut held until the browser hears it, and for `time` at least. With a real keyboard, Windows tells for each key
/// whether Ctrl was held with it. Here, it is only known when the browser reads the key, which can be late: released before, Ctrl L
/// is a letter for the page. Without an answer, somebody would type all the same.
fn hold_until_heard(profile: &Profile, before: usize, time: Duration) {
    let start = Instant::now();
    let is_heard = || shortcuts_heard(profile) > before;
    while start.elapsed() < time || (!is_heard() && start.elapsed() < Duration::from_secs(10)) {
        thread::sleep(Duration::from_millis(5));
    }
    if !is_heard() {
        println!("LATE the shortcut was not heard");
    }
}

/// What the field of the address holds, or why it cannot be read: the page is read all the same.
pub(crate) fn field_of(browser: &Browser) -> String {
    if browser.is_native() {
        return browser.typed().unwrap_or_default();
    }
    let field = "document.getElementById('address-field')?.value ?? ''";
    match browser.interface().try_eval(field) {
        Ok(text) => text.as_str().unwrap_or_default().to_owned(),
        Err(error) => format!("nothing that can be read: {error}"),
    }
}

/// What went wrong with each word: they are all typed and read, whatever happened to the ones before.
#[derive(Default)]
struct Problems(Vec<String>);

impl Problems {
    /// Types the word, then reads where it went, even if a key found nobody.
    fn type_and_check(&mut self, browser: &Browser, site: &Site, is_heard: bool) {
        let end = catch_unwind(AssertUnwindSafe(|| browser.type_keys(TYPED)));
        self.check(browser, site, &browser.take_places(), is_heard);
        if end.is_err() {
            self.0.push("no window for a key".to_owned());
        }
    }

    /// What the page has heard and what the field holds are always read, and said together: one says nothing about the other. The
    /// first of them is a flaw, and the second one a defect. `is_heard` tells whether Brume had heard the shortcut before the
    /// first letter: otherwise, the test shows more.
    fn check(&mut self, browser: &Browser, site: &Site, keys: &[String], is_heard: bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        let is_over = || field_of(browser) == TYPED && site.count("/ready") > 0;
        while !is_over() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(15));
        }
        // What the page tells takes some time too.
        thread::sleep(Duration::from_millis(500));
        let (field, heard) = (field_of(browser), heard(site));
        let is_there = site.count("/ready") > 0;
        let all = format!(
            "the field holds {field:?}, the page has heard {heard:?} (it listens: {is_there}), the shortcut was heard before the letters: {is_heard}, the keys went to {keys:?}"
        );
        println!("LETTERS {all}");
        if field != TYPED && !browser.is_native() {
            let seen = "(window.seenKeys ?? []).join('; ')";
            println!("SEEN {:?}", browser.interface().try_eval(seen));
        }
        // The page may know that the user asked for the address.
        let is_letter = |path: &&String| {
            let text = path.trim_start_matches("/heard?");
            !text.is_empty() && TYPED.contains(text)
        };
        if heard.iter().any(|path| is_letter(&path)) {
            self.0.push(format!("a leak: {all}"));
        }
        if !is_there {
            self.0.push(format!("nobody listened: {all}"));
        }
        if field != TYPED {
            self.0.push(format!("lost letters: {all}"));
        }
    }

    #[track_caller]
    fn end(self) {
        assert!(self.0.is_empty(), "{}", self.0.join("\n"));
    }
}

#[test]
fn a_page_does_not_read_an_address_typed_as_soon_as_the_browser_opens() {
    let (site, profile) = listening();
    let mut problems = Problems::default();
    for _ in 0..3 {
        site.forget();
        let before = shortcuts_heard(&profile);
        let browser = profile.start_at(&site.url("/"));
        if browser.is_native() {
            browser.hold(&[VK_CONTROL], VK_L, || {
                hold_until_heard(&profile, before, Duration::from_millis(100))
            });
        } else {
            let deadline = Instant::now() + Duration::from_secs(20);
            let field = "document.activeElement?.id === 'address-field'";
            let has_field = || {
                let answer = browser.interface().try_eval(field);
                answer.is_ok_and(|answer| answer == true)
            };
            // Without the field, somebody would type all the same: what the page hears then is what matters.
            browser.hold(&[VK_CONTROL], VK_L, || {
                follow_the_interface(&browser);
                while !has_field() && Instant::now() < deadline {
                    thread::sleep(Duration::from_millis(15));
                }
            });
        }
        let is_heard = shortcuts_heard(&profile) > before;
        problems.type_and_check(&browser, &site, is_heard);
        browser.kill();
    }
    problems.end();
}

/// Nobody looks whether the field is ready before the first letter.
#[test]
fn a_page_does_not_read_an_address_typed_right_behind_the_shortcut() {
    let (site, profile) = listening();
    let mut problems = Problems::default();
    // The keyboard is on its way to the page, then the page has it for good.
    for wait in [0, 1500] {
        site.forget();
        let before = shortcuts_heard(&profile);
        let browser = profile.start_at(&site.url("/"));
        if wait > 0 {
            follow_the_interface(&browser);
        }
        thread::sleep(Duration::from_millis(wait));
        browser.hold(&[VK_CONTROL], VK_L, || {
            hold_until_heard(&profile, before, Duration::from_millis(40))
        });
        let is_heard = shortcuts_heard(&profile) > before;
        problems.type_and_check(&browser, &site, is_heard);
        browser.kill();
    }
    problems.end();
}

/// The window is there long before the page and the interface.
#[test]
fn a_page_does_not_read_an_address_typed_before_the_interface_is_there() {
    let (site, profile) = listening();
    let mut problems = Problems::default();
    let (mut keys, mut is_heard, mut end) = (Vec::new(), false, Ok(()));
    let browser = profile.start_and(&[&site.url("/")], |desktop| {
        end = catch_unwind(AssertUnwindSafe(|| {
            let time = Duration::from_millis(40);
            let shortcut = || hold_until_heard(&profile, 0, time);
            keys.push(tap(desktop, &[VK_CONTROL], VK_L, shortcut));
            is_heard = shortcuts_heard(&profile) > 0;
            for letter in TYPED.to_ascii_uppercase().bytes() {
                keys.push(tap(desktop, &[], VIRTUAL_KEY(letter.into()), || {
                    thread::sleep(time)
                }));
            }
        }));
    });
    problems.check(&browser, &site, &keys, is_heard);
    if end.is_err() {
        problems.0.push("no window for a key".to_owned());
    }
    browser.kill();
    problems.end();
}

/// The engine throws away the keys of a page that has drawn nothing yet, and the interface listens before that. On a new tab,
/// nobody asks for the field.
#[test]
fn letters_typed_while_the_interface_comes_are_all_in_its_field() {
    let mut problems = Vec::new();
    let is_native = env::var("BRUME_OPTIONS").is_ok_and(|options| options.contains("--native"));
    let step = if is_native {
        "the window is shown"
    } else {
        "the interface asks for /index.html"
    };
    for count in 0..8 {
        let (site, profile) = listening();
        let (address, is_new_tab) = (site.url("/"), count % 2 == 1);
        let options = [address.as_str()];
        let mut keys = Vec::new();
        let options = &options[usize::from(is_new_tab)..];
        let browser = profile.start_and(options, |desktop| {
            wait_until("the interface", || {
                let steps = fs::read_to_string(profile.steps()).unwrap_or_default();
                steps.contains(step)
            });
            thread::sleep(Duration::from_millis(count * 15));
            if !is_new_tab {
                let shortcut = || hold_until_heard(&profile, 0, Duration::ZERO);
                keys.push(tap(desktop, &[VK_CONTROL], VK_L, shortcut));
            }
            for letter in TYPED.to_ascii_uppercase().bytes() {
                keys.push(tap(desktop, &[], VIRTUAL_KEY(letter.into()), || ()));
            }
        });
        let field = || {
            if browser.is_native() {
                return browser.typed().unwrap_or_default();
            }
            let field = "document.activeElement?.value ?? ''";
            browser.interface().eval(field).as_str().unwrap().to_owned()
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        while field() != TYPED && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(15));
        }
        if field() != TYPED {
            problems.push(format!(
                "{options:?} {:?}, the keys went to {keys:?}",
                field()
            ));
        }
        browser.kill();
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
