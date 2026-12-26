//! A frame of another site cannot ask anything under the name of the page.

use std::thread;

use serde_json::json;

use super::{
    desk::{Desk, GESTURE},
    harness::wait_until,
    server::{Answer, Site},
};

/// The same computer has two names, which are two sites for the engine.
const PAGE: &str = r"<!doctype html><title>Page</title><body><script>
for (const [host, path] of [['localhost', '/other'], ['localhost', '/nested'], ['localhost', '/written'], ['127.0.0.1', '/own']]) {
    const frame = document.createElement('iframe');
    frame.src = `http://${host}:${location.port}${path}`;
    document.body.append(frame);
}
</script>";

const OTHER: &str = r"<!doctype html><script>
const answers = [alert('a'), confirm('b'), prompt('Your password?')];
fetch('/other-ended?' + answers.join());
</script>";

/// A frame without an address, made by the first one, belongs to it.
const NESTED: &str = r"<!doctype html><body><script>
const inner = document.createElement('iframe');
document.body.append(inner);
fetch('/nested-ended?' + inner.contentWindow.prompt('Your password?'));
</script>";

const WRITTEN: &str = r"<!doctype html><body><script>
const inner = document.createElement('iframe');
inner.srcdoc = `<script>parent.fetch('/written-ended?' + prompt('Your password?'))<\/script>`;
document.body.append(inner);
</script>";

/// Waits for the user, since it belongs to the page.
const OWN: &str = r"<!doctype html><script>
fetch('/own-asks').then(() => setTimeout(() => fetch('/own-ended?' + prompt('Your name?')), 1000));
</script>";

#[test]
fn a_frame_of_another_site_asks_nothing_under_the_name_of_the_page() {
    let site = Site::start(&[
        ("/", Answer::Page(PAGE)),
        ("/other", Answer::Page(OTHER)),
        ("/nested", Answer::Page(NESTED)),
        ("/written", Answer::Page(WRITTEN)),
        ("/own", Answer::Page(OWN)),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the frames", || site.count("/own-asks") > 0);
    // The question of the page itself is still there: nobody answered it.
    thread::sleep(GESTURE * 2);
    let paths: Vec<String> = site
        .requests()
        .into_iter()
        .map(|request| request.path)
        .filter(|path| path.contains("-ended"))
        .collect();
    for expected in [
        "/other-ended?,false,",
        "/nested-ended?null",
        "/written-ended?null",
    ] {
        assert!(
            paths.iter().any(|path| path == expected),
            "{expected} in {paths:?}"
        );
    }
    assert_eq!(paths.len(), 3, "{paths:?}");
    drop(desk);
}
