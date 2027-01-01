//! What a site leaves on the disk after an ordinary end, in the places that `erasure` and `traces` do not try.

use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    harness::profile::{Profile, holders_of},
    server::{Answer::*, Site},
};

const MARK: &str = "leftmark";

/// Files of the site, a worker that stays, a session, a history, a question and a zoom.
const KEEPER: &str = "<title>leftmark</title><body><a id=file href=/leftmark-file.bin download>x</a><form action=/leftmark-form method=post><input id=field name=leftmark autocomplete=on></form><script>
    async function keep() {
      sessionStorage.setItem('key', 'leftmark-session');
      const root = await navigator.storage.getDirectory();
      const file = await (await root.getFileHandle('leftmark-own-file', { create: true })).createWritable();
      await file.write('leftmark-own-text');
      await file.close();
      await navigator.serviceWorker.register('/leftmark-worker.js');
      await navigator.serviceWorker.ready;
      for (let index = 0; index < 5; index++) history.pushState({ leftmark: index }, '', '/leftmark-place-' + index);
      name = 'leftmark-name';
      new BroadcastChannel('leftmark-channel').postMessage('leftmark');
      await new Promise((done) => { navigator.locks.request('leftmark-lock', done); });
      Notification.requestPermission();
      return 'kept';
    }
    </script>";

#[test]
fn a_site_leaves_nothing_in_the_less_known_places() {
    let site = Site::start(&[
        ("/", Page(KEEPER)),
        ("/leftmark-file.bin", File),
        (
            "/leftmark-worker.js",
            Script("onfetch = () => {}; const leftmark = 1;"),
        ),
        ("/leftmark-form", Page("<title>Sent</title>")),
    ]);
    let address = site.url_of("leftmark.localhost", "/");
    let profile = Profile::new("", json!({}));
    let visit = || {
        let browser = profile.start();
        let page = browser.open(&address);
        assert_eq!(page.eval("keep()"), "kept");
        browser.until("S.question?.permission === 'notifications'");
        let id = browser.get("S.question.id");
        browser.send(
            "answer-permission",
            json!({ "id": id, "allow": true, "remember": false }),
        );
        page.click("#file");
        browser.until("S.downloads[0]?.state === 'done'");
        browser.run("zoom-in");
        page.click("#field");
        page.type_text("leftmark-typed");
        page.eval("document.forms[0].submit(), 0");
        browser.until("S.page.title === 'Sent'");
        thread::sleep(Duration::from_secs(1));
        browser
    };
    visit().kill();
    let before = holders_of(&profile.data(), MARK);
    println!("while it runs: {} places", before.len());
    // Otherwise the search would prove nothing.
    assert!(before.len() >= 3, "{before:?}");
    visit().close();
    let left = holders_of(&profile.data(), MARK);
    println!("LEFT: {left:?}");
    assert_eq!(left, [""; 0]);
}
