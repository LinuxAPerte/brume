use std::{fs, net::Ipv4Addr, thread, time::Duration};

use serde_json::{Value, json};

use crate::{
    harness::{Browser, free_port, profile::Profile, wait_until},
    proxy::Proxy,
    server::{Answer::*, Request, Site},
};

#[test]
fn history_reload_and_stop() {
    let site = Site::start(&[
        ("/a", Page("<title>A</title><a id=next href=/b>next</a>")),
        ("/b", Page("<title>B</title>")),
        ("/silent", Silence),
    ]);
    let (a, b) = (site.url("/a"), site.url("/b"));
    let profile = Profile::new("", json!({}));
    let browser = profile.start();

    // Typed without a scheme, as in the address bar.
    browser.send(
        "navigate",
        json!({ "input": a.trim_start_matches("http://") }),
    );
    browser.loaded(&a).click("#next");
    browser.loaded(&b);
    browser.until("S.page.title === 'B' && S.page.canGoBack && !S.page.canGoForward");

    browser.run("back");
    browser.loaded(&a);
    browser.until("S.page.title === 'A' && !S.page.canGoBack && S.page.canGoForward");
    browser.run("forward");
    browser.loaded(&b);

    let before = site.count("/b");
    browser.run("reload");
    wait_until("the page is asked again", || site.count("/b") == before + 1);
    browser.loaded(&b);

    browser.send("navigate", json!({ "input": site.url("/silent") }));
    wait_until("the page is asked", || site.count("/silent") == 1);
    assert_eq!(browser.get("S.page.loading"), true);
    browser.run("stop");
    // The previous page is still there.
    browser.loaded(&b);
    browser.close();
}

#[test]
fn failed_pages_say_why() {
    let site = Site::start(&[
        ("/loop", Redirect("/loop")),
        ("/hang-up", HangUp),
        ("/a", Page("<title>A</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    for (path, error) in [("/loop", "too-many-redirects"), ("/hang-up", "interrupted")] {
        browser.send("navigate", json!({ "input": site.url(path) }));
        assert_eq!(browser.problem(), json!({ "kind": "load", "error": error }));
        assert_eq!(browser.get("S.page.url"), site.url(path));
    }

    let before = site.count("/hang-up");
    browser.run("reload");
    wait_until("the page is asked again", || {
        site.count("/hang-up") > before
    });
    assert_eq!(browser.problem()["error"], "interrupted");

    // An error page sent by the site is a page.
    browser.open(&site.url("/missing"));
    browser.open(&site.url("/a"));
    browser.close();
}

/// The engine does not say why: the message names the refusal among the possible reasons.
#[test]
fn a_site_that_refuses_the_connection_can_be_tried_again() {
    let port = free_port();
    let address = format!("http://{}:{port}/a", Ipv4Addr::LOCALHOST);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.send("navigate", json!({ "input": address }));
    assert_eq!(browser.problem()["kind"], "load");
    assert_eq!(browser.get("S.page.connection"), "none");
    let text = "document.getElementById('content').innerText";
    let text = browser.interface().eval(text).to_string();
    assert!(text.contains("refuse"), "{text}");

    let _site = Site::start_at(port, &[("/a", Page("<title>A</title>"))]);
    browser.run("reload");
    browser.loaded(&address);
    assert_eq!(browser.get("S.page.connection"), "local");
    browser.close();
}

#[test]
fn a_text_is_searched_on_duckduckgo() {
    // Nothing is behind this proxy: the search is asked, but never leaves the machine.
    let proxy = Proxy::start(&[]);
    let profile = Profile::new("", proxy.settings());
    let browser = profile.start();
    browser.send("navigate", json!({ "input": "rust & c++ language" }));
    assert_eq!(browser.problem()["kind"], "load");
    assert_eq!(
        browser.get("S.page.url"),
        "https://duckduckgo.com/?q=rust+%26+c%2B%2B+language"
    );
    assert!(proxy.was_asked("duckduckgo.com", 443));

    browser.send("navigate", json!({ "input": "shop.test/a b" }));
    browser.until("S.page.url === 'https://duckduckgo.com/?q=shop.test%2Fa+b'");
    browser.send("navigate", json!({ "input": "shop.test/a" }));
    browser.until("S.page.url === 'https://shop.test/a'");
    browser.close();
}

#[test]
fn an_address_can_be_opened_again() {
    const ARRIVED: &str = "!S.page.loading && S.page.connection === 'local'";
    let link = "<title>A</title><a id=link href=/slow>s</a>";
    let site = Site::start(&[
        ("/a", Page(link)),
        (
            "/held",
            HeldPage("<title>H</title><a id=link href=/slow>s</a>"),
        ),
        ("/slow", Silence),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let open = |path: &str| browser.send("navigate", json!({ "input": site.url(path) }));
    let shows = |path: &str| {
        let url = site.url(path);
        browser.until(&format!("{ARRIVED} && S.page.url === '{url}'"));
    };
    let page = browser.open(&site.url("/a"));
    // A part of the page that is already there, then the same one, then another.
    for path in ["/a#one", "/a#one", "/a#two"] {
        open(path);
        shows(path);
    }
    page.eval("history.pushState(null, '', '/b')");
    shows("/b");

    // The address that is already on its way.
    open("/held");
    wait_until("the page is asked", || site.count("/held") == 1);
    open("/held");
    open("/held");
    site.mend(true);
    shows("/held");
    browser.loaded(&site.url("/held")).click("#link");
    wait_until("the link is asked", || site.count("/slow") == 1);
    assert_eq!(browser.get("S.page.url"), site.url("/held"));
    browser.close();
}

const PURCHASE: &str = "<title>Purchase</title><form method=post action=/pay>
    <input type=hidden name=amount value=10><button id=pay>Pay</button></form>";
const PAID: &str = "<title>Paid</title>";
const ASKED: &str = "S.question?.dialog === 'resend'";

fn payments(site: &Site) -> usize {
    let requests = site.requests();
    let is_payment = |request: &&Request| request.path == "/pay" && request.body == b"amount=10";
    requests.iter().filter(is_payment).count()
}

/// What the engine said of each form, which nothing else shows when the test passes.
fn say_what_left(profile: &Profile) {
    let steps = fs::read_to_string(profile.steps()).unwrap_or_default();
    for step in steps
        .lines()
        .filter(|step| step.contains("a form or a reload"))
    {
        println!("{step}");
    }
}

/// Read when the test fails, next to the steps of the browser.
fn say_what_came(site: &Site, when: &str) {
    for request in site.requests() {
        let body = String::from_utf8_lossy(&request.body).into_owned();
        println!("{when}, the site had received {} {body:?}", request.path);
    }
}

fn pay<'a>(profile: &'a Profile, site: &Site) -> Browser<'a> {
    let browser = profile.start();
    browser.open(&site.url("/")).click("#pay");
    browser.until("S.page.title === 'Paid' && !S.page.loading");
    assert_eq!(payments(site), 1);
    browser
}

fn go_and_come_back(browser: &Browser, site: &Site) {
    browser.send("navigate", json!({ "input": site.url("/other") }));
    browser.until("S.page.title === 'Other' && !S.page.loading");
    browser.run("back");
}

fn answer(browser: &Browser, accept: bool) {
    browser.until(ASKED);
    let id = browser.get("S.question.id");
    let answer = json!({ "id": id, "accept": accept, "text": "", "silence": false });
    browser.send("answer-dialog", answer);
    browser.until("!S.question");
}

/// The engine sends the form again without a word to show its answer again: a payment would leave twice.
#[test]
fn a_payment_never_leaves_again_by_itself() {
    for paid in [Page(PAID), Headed("", "Cache-Control: no-store\r\n", PAID)] {
        let site = Site::start(&[
            ("/", Page(PURCHASE)),
            ("/pay", paid),
            ("/other", Page("<title>Other</title>")),
        ]);
        let profile = Profile::new("", json!({}));
        let browser = pay(&profile, &site);
        let has_still = |count: usize, when: &str| {
            thread::sleep(Duration::from_secs(2));
            say_what_came(&site, when);
            assert_eq!(payments(&site), count, "{when}");
        };
        let refuse = |count: usize, when: &str| {
            has_still(count, when);
            answer(&browser, false);
            has_still(count, &format!("{when} and a no"));
            assert_eq!(
                browser.get("[S.question, S.page.loading]"),
                json!([null, false])
            );
        };
        let load_itself = || {
            let page = browser.page(&site.url("/pay"));
            page.eval("setTimeout(() => location.reload()) && 0")
        };

        browser.run("reload");
        refuse(1, "after a reload");
        browser.loaded(&site.url("/pay"));
        assert_eq!(browser.get("S.page.title"), "Paid");
        // The page cannot ask without end what the user has refused.
        load_itself();
        has_still(1, "after a reload by the page");
        assert_eq!(browser.get("S.question"), Value::Null);

        browser.run("reload");
        answer(&browser, true);
        wait_until("the second payment", || payments(&site) == 2);
        browser.until("S.page.title === 'Paid' && !S.page.loading && !S.page.problem");
        // A script of the page has no other rights than a key, and its second try leaves the question as it is.
        load_itself();
        browser.until(ASKED);
        let id = browser.get("S.question.id");
        load_itself();
        has_still(2, "after two reloads by the page");
        assert_eq!(browser.get("S.question.id"), id);
        refuse(2, "after a reload by the page");

        go_and_come_back(&browser, &site);
        thread::sleep(Duration::from_secs(1));
        has_still(2, "after the button Back");
        // Otherwise, the engine had not kept the page, and the question is already there.
        if browser.get("S.question").is_null() {
            browser.run("reload");
        }
        refuse(2, "after the button Back and a reload");
        say_what_left(&profile);
        browser.close();
    }
}

/// The site has the form itself sent elsewhere, and only the engine tells that it would leave again from there.
#[test]
fn a_payment_that_the_site_passes_on_never_leaves_again_by_itself() {
    let site = Site::start(&[
        ("/", Page(PURCHASE)),
        ("/pay", PassOn("/paid")),
        ("/paid", Page(PAID)),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/")).click("#pay");
    browser.loaded(&site.url("/paid"));
    let has_one = |when: &str| {
        let requests = site.requests();
        let paid = requests.iter().filter(|request| request.path == "/paid");
        let bodies: Vec<_> = paid.map(|request| &*request.body).collect();
        assert_eq!(bodies, [b"amount=10"], "{when}");
    };
    has_one("after the form");
    browser.run("reload");
    thread::sleep(Duration::from_secs(2));
    has_one("after a reload");
    answer(&browser, false);
    thread::sleep(Duration::from_secs(2));
    has_one("after a reload and a no");
    say_what_left(&profile);
    browser.close();
}

/// Most sites answer a form this way, and the engine sends nothing again.
#[test]
fn a_page_where_the_site_leads_a_form_is_loaded_again_without_a_question() {
    let site = Site::start(&[
        ("/", Page(PURCHASE)),
        ("/pay", Redirect("/thanks")),
        ("/thanks", Page("<title>Thanks</title>")),
        ("/other", Page("<title>Other</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/")).click("#pay");
    browser.loaded(&site.url("/thanks"));
    let reload = |when: &str| {
        let count = site.count("/thanks");
        browser.run("reload");
        thread::sleep(Duration::from_secs(2));
        assert_eq!(browser.get("S.question"), Value::Null, "{when}");
        assert_eq!(site.count("/thanks"), count + 1, "{when}");
        assert_eq!(payments(&site), 1, "{when}");
    };
    reload("after a reload");
    go_and_come_back(&browser, &site);
    browser.until("S.page.title === 'Thanks' && !S.page.loading");
    reload("after the button Back and a reload");
    say_what_left(&profile);
    browser.close();
}

#[test]
fn the_answer_to_a_form_that_was_not_kept_comes_back_after_a_yes() {
    let site = Site::start(&[
        ("/", Page(PURCHASE)),
        ("/pay", Headed("", "Cache-Control: no-store\r\n", PAID)),
        ("/other", Page("<title>Other</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = pay(&profile, &site);
    go_and_come_back(&browser, &site);
    browser.until(ASKED);
    say_what_came(&site, "after the button Back");
    assert_eq!(payments(&site), 1);
    answer(&browser, true);
    wait_until("the second payment", || payments(&site) == 2);
    browser.loaded(&site.url("/pay"));
    assert_eq!(browser.get("S.page.title"), "Paid");
    // The yes was for once.
    browser.run("reload");
    answer(&browser, false);
    thread::sleep(Duration::from_secs(2));
    assert_eq!(payments(&site), 2);
    say_what_left(&profile);
    browser.close();
}
