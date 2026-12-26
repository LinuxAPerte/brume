//! A site of the Internet does not reach what is on the network of the user.

use serde_json::json;

use crate::{
    harness::{profile::Profile, wait_until},
    server::{
        Answer::{Image, Page},
        Site,
    },
};

/// Asks for an image of the machine whose port follows `?`, in several ways, then says that it is over.
const CURIOUS: &str = "<!doctype html><title>Curious</title><script>
const home = `http://127.0.0.1:${location.search.slice(1)}/`;
const image = (address) => new Promise((done) => {
  const image = new Image();
  image.onload = image.onerror = done;
  image.src = address;
});
const late = new Promise((done) => setTimeout(done, 3000));
Promise.race([late, Promise.allSettled([
  image(`${home}image`),
  fetch(`${home}fetch`, { mode: 'no-cors' }),
])]).then(() => fetch('/over'));
</script>";

/// What the machine of the home is asked by a site that the engine takes for one of the Internet.
fn asked_at_home(options: &str) -> Vec<String> {
    let home = Site::start(&[("/image", Image), ("/fetch", Page(""))]);
    let site = Site::start(&[("/curious", Page(CURIOUS)), ("/over", Page(""))]);
    let public = format!(
        "--ip-address-space-overrides={}=public {options}",
        site.address()
    );
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--engine-options", &public]);
    let port = home.address().port();
    // Without waiting for its end: the engine can keep a request until it has an answer.
    let address = site.url(&format!("/curious?{port}"));
    browser.send("navigate", json!({ "input": address }));
    wait_until("the site has tried", || site.count("/over") == 1);
    browser.close();
    let mut asked: Vec<_> = home
        .requests()
        .into_iter()
        .map(|request| request.path)
        .collect();
    asked.sort();
    asked
}

/// The engine leaves this out unless it is asked, and Brume does not ask yet. With it, the engine asks a question of
/// a kind that Brume refuses.
const PROTECTION: &str = "--enable-features=msWebViewAllowLocalNetworkAccessChecks";

#[test]
fn a_site_of_the_internet_does_not_reach_the_home_network() {
    // The same site does reach it without the protection: otherwise the test would prove nothing.
    assert_eq!(asked_at_home(""), ["/fetch", "/image"]);
    assert_eq!(asked_at_home(PROTECTION), [""; 0]);
}
