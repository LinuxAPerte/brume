//! The Turbo mode of a site: no script of the other sites, and no film before a press.

use serde_json::json;

use crate::{
    harness::profile::Profile,
    server::{Answer::*, Site},
};

const LOADED: &str = "document.readyState === 'complete' && window.own";
const PLAYS: &str = "film.paused === false && film.currentTime > 0";

#[test]
fn a_turbo_site_only_runs_its_own_scripts() {
    let other = Site::start(&[("/other.js", Script("window.other = true"))]);
    let page = format!(
        "<title>Page</title><script src=/own.js></script><script src='{}'></script>
         <button id=play onclick='film.play()'>x</button><video id=film src=/clip.mp4 autoplay muted loop>",
        other.url_of("localhost", "/other.js")
    );
    let site = Site::start(&[
        ("/", Page(page.leak())),
        ("/own.js", Script("window.own = true")),
        ("/clip.mp4", Clip),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let address = site.url("/");
    browser.open(&address);
    let page = browser.loaded(&address);
    page.until(&format!("window.other && {PLAYS}"));

    let choose = |included: bool| {
        let choice = json!({ "site": "127.0.0.1", "list": "turbo", "included": included });
        browser.send("set-site", choice);
        browser.until(&format!("S.page.turbo === {included}"));
        other.forget();
        browser.run("reload");
        browser.until("!S.page.loading");
        let page = browser.loaded(&address);
        page.until(LOADED);
        page
    };
    let page = choose(true);
    page.until("film.readyState === 4 && film.paused");
    assert_eq!(
        page.eval("[window.own, window.other ?? false].join()"),
        "true,false"
    );
    assert_eq!(other.count("/other.js"), 0);
    page.click("#play");
    page.until(PLAYS);

    // Without the blocker, the site is as its owner made it.
    let unblocked =
        |included: bool| json!({ "site": "127.0.0.1", "list": "unblocked", "included": included });
    browser.send("set-site", unblocked(true));
    let page = choose(true);
    page.until(&format!("window.other && {PLAYS}"));
    browser.send("set-site", unblocked(false));

    let page = choose(false);
    page.until(&format!("window.other && {PLAYS}"));
    browser.close();
}
