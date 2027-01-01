//! "Say no to tracking": what the sites receive, and what their pages can read.

use serde_json::json;

use crate::{
    harness::{profile::Profile, wait_until},
    server::{Answer, Site},
    settings_pages::{in_each_style, open_settings, reach},
};

const PAGE: &str =
    "<title>Shop</title><script>first = navigator.globalPrivacyControl ?? null</script>
    <img src='/lamp.png'><iframe src='/frame'></iframe>";
const FRAME: &str = "<script>top.framed = navigator.globalPrivacyControl ?? null</script>";
const READ: &str = "[first, window.framed]";

#[test]
fn every_request_says_no_until_the_switch_is_off() {
    let paths = ["/on", "/without-blocker", "/off"];
    let pages = paths.map(|path| (path, Answer::Page(PAGE)));
    let site = Site::start(&[&pages[..], &[("/frame", Answer::Page(FRAME))]].concat());
    for mut settings in in_each_style(json!({ "language": "english" })) {
        settings["refuseTracking"] = json!(true);
        let profile = Profile::new("", settings);
        let browser = profile.start();
        let said = |path: &str| {
            site.forget();
            let page = browser.open(&site.url(path));
            page.until("document.readyState === 'complete'");
            let headers = site.requests().into_iter().map(|request| {
                let said = request.headers.get("sec-gpc").cloned();
                (request.path, said)
            });
            let headers = headers.filter(|(path, _)| !path.contains("favicon"));
            (page.eval(READ), headers.collect::<Vec<_>>())
        };
        let (read, headers) = said("/on");
        assert_eq!(read, json!([true, true]));
        assert_eq!(headers.len(), 3, "{headers:?}");
        let is_no = |(_, said): &(String, Option<String>)| said.as_deref() == Some("1");
        assert!(headers.iter().all(is_no), "{headers:?}");
        // The shield counts what is stopped, and nothing was.
        assert_eq!(browser.get("S.page.blocked"), 0);

        // The site receives it too when the blocker is off for it.
        let excepted = json!({ "list": "unblocked", "site": "127.0.0.1", "included": true });
        browser.send("set-site", excepted);
        browser.until("S.settings.unblockedSites.length === 1");
        let (read, headers) = said("/without-blocker");
        assert_eq!(read, json!([true, true]));
        assert!(headers.iter().all(is_no), "{headers:?}");

        let interface = open_settings(&browser, "Privacy");
        reach(&interface, "#refusal");
        interface.click("#refusal");
        browser.until("!S.settings.refuseTracking");
        // The engine takes the new rules a little later.
        wait_until("nothing is said any more", || {
            let (read, headers) = said("/off");
            read == json!([null, null])
                && headers.len() == 3
                && headers.iter().all(|(_, said)| said.is_none())
        });
        browser.close();
    }
}
