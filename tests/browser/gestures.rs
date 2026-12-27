//! The small movements that answer what has just happened.

use serde_json::{Value, json};

use crate::{
    harness::{Browser, devtools, profile::Profile},
    motion::IS_QUIET,
    server::{Answer::*, Site},
    settings_pages::in_each_style,
};

/// Notes what the code of the interface moves, and how.
const WATCH: &str = "globalThis.answers = [];
    const animate = Element.prototype.animate;
    Element.prototype.animate = function (frames, timing) {
      const place = this.closest('button')?.id || this.closest('[data-group]')?.className || '';
      answers.push([place, Object.keys(frames).join(), timing.duration, timing.easing]);
      return animate.call(this, frames, timing);
    }; 1";

fn answered(interface: &devtools::Page, place: &str, what: &str) {
    interface.until(&format!(
        "answers.some(([place, what]) => place === '{place}' && what.startsWith('{what}'))"
    ));
}

/// The places that moved since the last time, once all is quiet.
fn places(interface: &devtools::Page) -> Value {
    interface.until(IS_QUIET);
    interface.eval("answers.splice(0).map(([place]) => place).filter(Boolean)")
}

fn group(browser: &Browser, command: Value) {
    browser.send("group", command);
}

#[test]
fn a_button_answers_what_has_just_happened_and_only_that() {
    let site = Site::start(&[
        (
            "/a",
            Page("<title>A</title><a id=file href=/data.bin>x</a>"),
        ),
        ("/b", Page("<title>B</title>")),
        ("/data.bin", File),
    ]);
    for settings in in_each_style(json!({})) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let page = browser.open(&site.url("/a"));
        let interface = browser.interface();
        interface.until(IS_QUIET);
        interface.eval(WATCH);

        browser.run("reload");
        answered(&interface, "reload-button", "rotate");
        places(&interface);

        let bookmark = json!({ "title": "A", "url": site.url("/a"), "folder": "" });
        browser.send("add-bookmark", bookmark);
        answered(&interface, "bookmark-button", "scale");
        places(&interface);

        page.click("#file");
        browser.until("S.downloads.some((item) => item.state === 'done')");
        answered(&interface, "downloads-button", "");
        places(&interface);

        // The star of the other tab is not a new one, and neither is what it had loaded.
        let first = browser.get("S.tabs.active");
        browser.open_tab(&site.url("/b"));
        places(&interface);
        browser.send("select-tab", json!({ "id": first }));
        browser.until("S.page.title === 'A'");
        assert_eq!(places(&interface), json!([]));

        group(
            &browser,
            json!({ "action": "new", "tab": first, "name": "G" }),
        );
        browser.until("S.tabs.groups.length === 1");
        places(&interface);
        let id = browser.get("S.tabs.groups[0].id");
        let other = browser.get("S.tabs.list.find((tab) => !tab.group).id");
        group(
            &browser,
            json!({ "action": "move", "tab": other, "group": id }),
        );
        answered(&interface, "tab-group", "scale");
        let all = interface.eval("answers");
        for one in all.as_array().unwrap() {
            assert!(one[2].as_f64().unwrap() <= 260.0, "{one}");
            assert!(!one[3].as_str().unwrap().contains("steps"), "{one}");
        }
        browser.close();
    }
}
