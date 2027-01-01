//! The network that leaves and comes back, while a page is in use. Only the page of the test loses it.

use serde_json::json;

use crate::{
    harness::{devtools::Page as View, profile::Profile},
    sealed::type_in,
    server::{Answer::*, Site},
};

const TOOL: &str = "<title>Tool</title><textarea id=text></textarea><script>
    const save = () => fetch('/save', { method: 'POST', body: text.value }).then(({ ok }) => ok, () => false);
    </script>";

fn cut(view: &View, offline: bool) {
    let speed = json!({ "offline": offline, "latency": 0, "downloadThroughput": -1, "uploadThroughput": -1 });
    view.call("Network.emulateNetworkConditions", speed);
}

#[test]
fn a_tool_goes_on_once_the_network_is_back() {
    let site = Site::start(&[
        ("/", Page(TOOL)),
        ("/next", Page("<title>Next</title>")),
        ("/save", Reply("204 No Content", "")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_at(&site.url("/"));
    let view = browser.loaded(&site.url("/"));
    view.call("Network.enable", json!({}));
    type_in(&view, "#text", "Avant la coupure. ");
    cut(&view, true);
    assert_eq!(view.eval("save()"), false);
    view.type_text("Pendant. ");
    assert_eq!(browser.get("S.page.problem"), json!(null), "the page stays");
    cut(&view, false);
    assert_eq!(view.eval("save()"), true);
    let saved = site
        .requests()
        .into_iter()
        .rfind(|request| request.path == "/save");
    assert_eq!(
        saved.unwrap().body,
        "Avant la coupure. Pendant. ".as_bytes()
    );

    // A page that is asked for meanwhile says why it does not come, then comes.
    view.eval("text.value = ''");
    cut(&view, true);
    browser.send("navigate", json!({ "input": site.url("/next") }));
    assert_eq!(
        browser.problem(),
        json!({ "kind": "load", "error": "offline" })
    );
    cut(&view, false);
    browser.run("reload");
    browser.loaded(&site.url("/next"));
    browser.close();
}

#[test]
fn a_text_is_still_there_after_the_computer_slept() {
    let site = Site::start(&[("/", Page(TOOL)), ("/save", Reply("204 No Content", ""))]);
    let profile = Profile::new("", json!({}));
    let mut browser = profile.start_at(&site.url("/"));
    let view = browser.loaded(&site.url("/"));
    type_in(&view, "#text", "Avant la veille. ");
    view.eval("window.life = 1");
    browser.sleep_and_wake();
    let view = browser.loaded(&site.url("/"));
    view.type_text("Après.");
    assert_eq!(
        view.eval("[window.life, text.value]"),
        json!([1, "Avant la veille. Après."])
    );
    assert_eq!(view.eval("save()"), true);
    browser.close_with_a_text();
}
