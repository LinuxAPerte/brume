use serde_json::json;

use crate::{
    harness::{Browser, profile::Profile},
    server::{Answer::*, Site},
};

const LINKS: &str = "<title>L</title>
    <a id=link href='/link?utm_source=x&id=1&fbclid=2&q=a%20b+c&gclid=3#part'>a</a>
    <a id=window target=_blank href='/window?gclid=1&id=2'>b</a>
    <a id=redirect href=/redirect>c</a>
    <a id=alone href='/alone?utm_source=x&utm_medium=y#part'>d</a>";

fn site() -> Site {
    Site::start(&[
        ("/links", Page(LINKS)),
        ("/link", Page("")),
        ("/window", Page("")),
        ("/typed", Page("")),
        ("/redirect", Redirect("/target?id=3&utm_medium=x")),
        ("/target", Page("")),
        ("/alone", Page("")),
    ])
}

/// What the server received for this page, parameters included.
fn received(site: &Site, page: &str) -> Vec<String> {
    let paths = site.requests().into_iter().map(|request| request.path);
    paths.filter(|path| path.starts_with(page)).collect()
}

fn follow(browser: &Browser, site: &Site, link: &str, target: &str) {
    browser.open(&site.url("/links")).click(link);
    browser.loaded(&site.url(target));
}

#[test]
fn servers_never_receive_tracking_parameters() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let typed = site.url("/typed?utm_source=x&id=1&fbclid=2&gclid=3#end");
    browser.send("navigate", json!({ "input": typed }));
    browser.loaded(&site.url("/typed?id=1#end"));
    assert_eq!(received(&site, "/typed"), ["/typed?id=1"]);

    follow(&browser, &site, "#link", "/link?id=1&q=a%20b+c#part");
    assert_eq!(received(&site, "/link?"), ["/link?id=1&q=a%20b+c"]);

    follow(&browser, &site, "#redirect", "/target?id=3");
    assert_eq!(received(&site, "/target"), ["/target?id=3"]);

    follow(&browser, &site, "#alone", "/alone#part");
    assert_eq!(received(&site, "/alone"), ["/alone"]);

    follow(&browser, &site, "#window", "/window?id=2");
    assert_eq!(received(&site, "/window"), ["/window?id=2"]);
    browser.close();
}

#[test]
fn cleaning_can_be_turned_off() {
    let site = site();
    let profile = Profile::new("", json!({ "cleanLinks": false }));
    let browser = profile.start();
    browser.open(&site.url("/typed?utm_source=x&id=1"));
    follow(&browser, &site, "#window", "/window?gclid=1&id=2");
    browser.close();
}
