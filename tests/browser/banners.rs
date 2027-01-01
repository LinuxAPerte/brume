//! The banners about cookies: hidden by a list of the blocker, for who wants it.

use serde_json::json;

use crate::{
    harness::profile::Profile,
    https::untrusted,
    proxy::Proxy,
    server::{Answer, Site},
    settings_pages::{in_each_style, open_settings, reach},
};

const PAGE: &str = "<title>Shop</title><style>body { overflow: hidden }</style>
    <div id='consent-wall'>We value your privacy</div><p style='height: 3000px'>A lamp</p>";
const LIST: &str = "[Adblock Plus 2.0]\n###consent-wall\n||one.test^\n||two.test^\n127.0.0.1##body:style(overflow: auto !important)\n";
const IS_SHOWN: &str =
    "getComputedStyle(document.querySelector('#consent-wall')).display !== 'none'";

#[test]
fn the_switch_hides_the_banners_and_brings_them_back() {
    let site =
        Site::start(&["/before", "/hidden", "/after"].map(|path| (path, Answer::Page(PAGE))));
    let service = Site::start_secure(
        &[(
            "/uAssets/thirdparties/easylist-cookies.txt",
            Answer::Reply("200 OK", LIST),
        )],
        untrusted(),
    );
    let proxy = Proxy::start(&[
        ("ublockorigin.github.io", 443, service.address()),
        ("127.0.0.1", site.address().port(), site.address()),
    ]);
    for mut settings in in_each_style(json!({ "language": "english" })) {
        let with_proxy = proxy.settings();
        let shared = with_proxy.as_object().unwrap().clone();
        settings.as_object_mut().unwrap().extend(shared);
        let profile = Profile::new("", settings);
        let browser = profile.start();
        let page = browser.open(&site.url("/before"));
        assert_eq!(page.eval(IS_SHOWN), true);
        let ignored = json!({ "ignore": true });
        browser
            .blocker()
            .call("Security.setIgnoreCertificateErrors", ignored);

        let interface = open_settings(&browser, "Privacy");
        reach(&interface, "#banners");
        interface.click("#banners");
        browser.until("S.settings.hideBanners && !S.blocker.updating && S.blocker.filters >= 3");
        let page = browser.open(&site.url("/hidden"));
        page.until(&format!("!({IS_SHOWN})"));
        // The page was locked behind its banner.
        page.until("getComputedStyle(document.body).overflow === 'auto'");

        let interface = open_settings(&browser, "Privacy");
        reach(&interface, "#banners");
        interface.click("#banners");
        browser.until("!S.settings.hideBanners && !S.blocker.updating && S.blocker.filters < 3");
        let page = browser.open(&site.url("/after"));
        page.until("document.readyState === 'complete'");
        std::thread::sleep(std::time::Duration::from_secs(1));
        assert_eq!(page.eval(IS_SHOWN), true);

        // Without the blocker, nothing hides them: the switch says so.
        browser.set("blocker", json!(false));
        let interface = open_settings(&browser, "Privacy");
        interface.until("document.querySelector('#banners').disabled");
        browser.close();
        assert!(profile.has_only_the_test_list());
    }
}
