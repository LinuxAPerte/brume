//! Brume proposes to stay signed in when the user signs in, and the site then remembers them.

use serde_json::{Value, json};

use crate::{
    harness::{Browser, profile::Profile},
    server::{Answer, Site},
    settings_pages::in_each_style,
};

const LOGIN: &str = "<title>Login</title>
    <form action='/home' method='post'><input id='name'><input id='password' type='password'><button id='send'>Sign in</button></form>
    <div><input id='code' type='password'><button id='script' onclick=\"document.cookie = 'user=ann; max-age=999999'; document.title = 'In'\">Sign in</button></div>";
const HOME: &str = "<title>Home</title><script>
    if (location.search !== '?look') document.cookie = 'user=ann; max-age=999999'</script>home";

fn site() -> Site {
    Site::start(&[
        ("/login", Answer::Page(LOGIN)),
        ("/home", Answer::Page(HOME)),
    ])
}

fn sign_in(browser: &Browser, site: &Site) {
    let page = browser.open(&site.url_of("localhost", "/login"));
    page.click("#name");
    page.type_text("ann");
    page.click("#password");
    page.type_text("a long secret");
    page.click("#send");
    browser.until("S.page?.url?.endsWith('/home') && S.page.painted");
}

/// What the site knows of the user when they come back.
fn cookie(browser: &Browser, site: &Site) -> Value {
    let page = browser.open(&site.url_of("localhost", "/home?look"));
    page.eval("document.cookie")
}

#[test]
fn a_site_kept_when_the_user_signs_in_still_knows_them_after_three_ends() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    sign_in(&browser, &site);
    browser.until("S.offer?.kind === 'stay' && S.offer.site === 'localhost'");
    let interface = browser.interface();
    interface.until("document.querySelector('.is-offer .is-primary')");
    interface.allow(".is-offer .is-primary");
    browser.until("S.offer === null && S.settings.keptSites.includes('localhost')");
    // Nothing is asked for a site that is already kept.
    sign_in(&browser, &site);
    assert_eq!(browser.get("S.offer"), json!(null));
    browser.close();
    for _ in 0..3 {
        let browser = profile.start();
        assert_eq!(cookie(&browser, &site), json!("user=ann"));
        browser.close();
    }
}

#[test]
fn a_refusal_counts_until_the_end_and_the_site_is_forgotten() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url_of("localhost", "/login"));
    // A page can sign in with a script, without a form.
    page.click("#code");
    page.type_text("a long secret");
    assert_eq!(browser.get("S.offer"), json!(null));
    page.click("#script");
    browser.until("S.offer?.kind === 'stay'");
    browser.send("answer-offer", json!({ "offer": "stay", "accepts": false }));
    browser.until("S.offer === null");
    sign_in(&browser, &site);
    assert_eq!(browser.get("S.offer"), json!(null));
    browser.close();
    let browser = profile.start();
    assert_eq!(cookie(&browser, &site), json!(""));
    browser.close();
}

#[test]
fn nothing_is_proposed_for_a_hidden_site_or_when_every_site_is_kept() {
    let site = site();
    for settings in [
        json!({ "veiledSites": ["localhost"] }),
        json!({ "forgetSites": false }),
    ] {
        let profile = Profile::new("", settings);
        let browser = profile.start();
        sign_in(&browser, &site);
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert_eq!(browser.get("S.offer"), json!(null));
        browser.close();
    }
}

/// The two sentences that a new user is told: both begin with the shield in the address.
#[test]
fn the_shield_keeps_a_site_signed_in_and_stops_blocking_there() {
    for settings in in_each_style(json!({ "language": "french" })) {
        let site = site();
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        browser.open(&site.url_of("localhost", "/home"));
        let interface = browser.interface();
        let line = |id: &str| {
            interface.eval(&format!(
                "document.querySelector('#{id}').closest('.option').querySelector('label, strong, span').textContent"
            ))
        };
        interface.click(".address .chip");
        interface.until("document.querySelector('#site-kept')");
        assert_eq!(line("site-kept"), json!("Rester connecté à ce site"));
        interface.click("#site-kept");
        browser.until("S.page.kept");
        let seen = site.count("/home");
        interface.click("#site-blocker");
        browser.until("S.page.blockerOff && !S.page.loading");
        // The page is loaded again by itself.
        crate::harness::wait_until("the page again", || site.count("/home") > seen);
        browser.close();
        let browser = profile.start_with(&["--web"]);
        assert_eq!(cookie(&browser, &site), json!("user=ann"));
        browser.close();
    }
}
