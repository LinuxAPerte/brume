//! What the user did in a page is still there when they come back to it.

use serde_json::json;

use super::{DELAYS, hide_until_others_close, select, site, step};
use crate::{
    harness::{devtools::Page as View, profile::Profile},
    server::{Answer::*, Site},
};

/// The work of the user that a closed page would lose, and what shows that it is still there.
const WORKS: [(&str, &str, Work, &str); 23] = [
    (
        "Refused",
        "<form onsubmit='return false'><textarea id=on></textarea><input type=password value=x>
         <button id=press>x</button></form>",
        Work::TypeAndPress,
        "document.querySelector('#on').value === 'work'",
    ),
    (
        "Editor",
        "<textarea id=on oninput='window.kept = this.value; this.value = \"\"'></textarea>",
        Work::Type,
        "window.kept === 'work'",
    ),
    (
        "Lines",
        "<textarea id=on oninput='window.kept = (window.kept ?? \"\") + this.value; this.value = \"\"'>
         </textarea>",
        Work::TypeLines,
        "window.kept.startsWith('work')",
    ),
    (
        "Keys",
        "<script>onkeydown = (event) => {
           window.kept = (window.kept ?? '') + event.key;
           event.preventDefault();
         }</script>",
        Work::Keys,
        "window.kept === 'work'",
    ),
    (
        "Shadow",
        "<div id=host></div><script>
         window.field = host.attachShadow({ mode: 'closed' }).appendChild(document.createElement('input'));
         </script>",
        Work::Type,
        "window.field.value === 'work'",
    ),
    (
        "Canvas",
        "<canvas id=press onpointerdown='window.kept = true'></canvas>",
        Work::Press,
        "window.kept === true",
    ),
    (
        "Quiz",
        "<button id=press onclick='window.kept = (window.kept ?? 0) + 1'>x</button>",
        Work::Press,
        "window.kept >= 3",
    ),
    (
        "Picture",
        "<div id=on contenteditable></div>",
        Work::Insert,
        "document.querySelector('#on img') !== null",
    ),
    (
        "Pasted",
        "<div id=on contenteditable
          onpaste='event.preventDefault(); window.kept = event.isTrusted'></div>",
        Work::Paste,
        "window.kept === true",
    ),
    (
        "Inside",
        "<body style='margin: 0'><div id=block style='height: 100vh; overflow: auto'>
         <p style='height: 9000px'></div>",
        Work::Scroll,
        "document.querySelector('#block').scrollTop === 5000",
    ),
    (
        "Once",
        "<button id=press onclick='window.kept = true'>x</button>",
        Work::Press,
        "window.kept === true",
    ),
    (
        "Menu",
        "<a href='javascript:void(window.kept = true)' id=press>x</a>",
        Work::Press,
        "window.kept === true",
    ),
    (
        "Route",
        "<a href=/elsewhere id=press onclick='event.preventDefault(); window.kept = true;
          history.pushState(0, \"\", location.href)'>x</a>",
        Work::Press,
        "window.kept === true",
    ),
    (
        "Search",
        "<input type=search id=on>",
        Work::Type,
        "document.querySelector('#on').value === 'work'",
    ),
    ("Slides", LISTENS, Work::Key("ArrowRight"), "window.kept === 'ArrowRight'"),
    ("Space", LISTENS, Work::Key(" "), "window.kept === ' '"),
    ("Escape", LISTENS, Work::Key("Escape"), "window.kept === 'Escape'"),
    (
        "Removed",
        "<iframe id=press srcdoc='<button style=\"width: 90vw; height: 90vh\"
          onclick=\"parent.kept = true; frameElement.remove()\">x</button>'></iframe>",
        Work::Press,
        "window.kept === true",
    ),
    (
        "Elsewhere",
        "<iframe id=press></iframe><script>
         press.src = `http://localhost:${location.port}/button`;
         onmessage = () => { window.kept = true }</script>",
        Work::Press,
        "window.kept === true",
    ),
    (
        "Feed",
        "<div style='height: 3000px'></div><script>onscroll = () => {
           if (window.kept) return;
           window.kept = true;
           document.body.append(Object.assign(document.createElement('p'), { style: 'height: 9000px' }));
         }</script>",
        Work::ScrollFar,
        "scrollY === 8000",
    ),
    (
        "Film",
        "<video id=film src=/film></video>",
        Work::Watch,
        "film.currentTime > 0",
    ),
    (
        "Chosen",
        "<input type=file id=on onchange='window.kept = this.files[0].name; this.value = \"\"'>",
        Work::Choose,
        "window.kept === 'Cargo.toml'",
    ),
    (
        "Given",
        "<div id=on style='height: 90vh'></div><script>
         ondragover = (event) => event.preventDefault();
         ondrop = (event) => { event.preventDefault(); window.kept = event.isTrusted }</script>",
        Work::Drop,
        "window.kept === true",
    ),
];

const LISTENS: &str = "<script>onkeydown = (event) => { window.kept = event.key }</script>";
const BUTTON: &str =
    "<button style='width: 90vw; height: 90vh' onclick='parent.postMessage(1, \"*\")'>x</button>";

enum Work {
    Type,
    TypeAndPress,
    TypeLines,
    /// On the keyboard, without any field.
    Keys,
    /// Until the page has what it wants.
    Press,
    Insert,
    /// The page takes it itself. What the clipboard of the PC holds is not read.
    Paste,
    Scroll,
    Key(&'static str),
    /// Lower than the page went before.
    ScrollFar,
    /// Until the middle.
    Watch,
    /// A file, which the page then takes out of its field.
    Choose,
    Drop,
}

/// Stops a film in the middle, without any press in the page.
pub fn watch(page: &View) {
    let script = "(async () => {
        await film.play();
        while (film.currentTime === 0) await new Promise((done) => setTimeout(done, 20));
        film.pause() })()";
    let play = json!({ "expression": script, "userGesture": true, "awaitPromise": true });
    page.call("Runtime.evaluate", play);
    page.until("film.paused && film.currentTime > 0");
}

#[test]
fn the_work_of_the_user_is_never_lost() {
    let mut pages = WORKS
        .map(|(title, body, ..)| {
            let page = format!("<!doctype html><title>{title}</title>{body}");
            (format!("/{title}").leak() as &str, Page(page.leak()))
        })
        .to_vec();
    pages.extend([("/button", Page(BUTTON)), ("/film", Clip)]);
    let work = Site::start(&pages);
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&DELAYS);
    for (title, _, how, proof) in &WORKS {
        let page = browser.open_tab(&work.url(&format!("/{title}")));
        page.eval("(window.field ?? document.querySelector('#on'))?.focus()");
        match how {
            Work::Type => page.type_text("work"),
            Work::TypeAndPress => {
                page.type_text("work");
                page.click("#press");
            }
            Work::TypeLines => ["work", " ", "\n"]
                .iter()
                .for_each(|text| page.type_text(text)),
            Work::Keys => {
                for key in ["w", "o", "r", "k"] {
                    for kind in ["keyDown", "keyUp"] {
                        page.call(
                            "Input.dispatchKeyEvent",
                            json!({ "type": kind, "key": key, "text": key }),
                        );
                    }
                }
            }
            Work::Press => {
                while page.eval(proof) != true {
                    page.click("#press");
                }
            }
            Work::Paste => {
                while page.eval(proof) != true {
                    page.call(
                    "Input.dispatchKeyEvent",
                    json!({ "type": "rawKeyDown", "key": "v", "code": "KeyV", "modifiers": 2, "commands": ["paste"] }),
                );
                }
            }
            Work::Insert => {
                page.eval("document.execCommand('insertHTML', false, '<img src=/x>')");
            }
            Work::Key(key) => {
                let key = json!({ "type": "rawKeyDown", "key": key, "code": key });
                page.call("Input.dispatchKeyEvent", key);
            }
            Work::ScrollFar => {
                page.eval("scrollTo(0, 1000)");
                page.until("window.kept");
                page.eval("scrollTo(0, 8000)");
            }
            Work::Watch => {
                watch(&page);
            }
            Work::Choose => {
                let field = page.call(
                    "Runtime.evaluate",
                    json!({ "expression": "document.querySelector('#on')" }),
                );
                let file = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
                let given = json!({ "files": [file], "objectId": field["result"]["objectId"] });
                page.call("DOM.setFileInputFiles", given);
                page.until(proof);
            }
            Work::Drop => {
                for kind in ["dragEnter", "dragOver", "drop"] {
                    let data = json!({ "items": [{ "mimeType": "text/plain", "data": "x" }], "dragOperationsMask": 1 });
                    page.call(
                        "Input.dispatchDragEvent",
                        json!({ "type": kind, "x": 50, "y": 50, "data": data }),
                    );
                }
            }
            Work::Scroll => {
                page.eval("document.querySelector('#block').scrollTop = 5000");
            }
        }
    }
    hide_until_others_close(&browser, &site);
    let is_closed = |(title, ..): &&(&str, &str, Work, &str)| browser.get(&step(title)) == "closed";
    let lost: Vec<_> = WORKS.iter().filter(is_closed).map(|work| work.0).collect();
    assert_eq!(lost, [""; 0]);
    for (title, _, _, proof) in &WORKS {
        select(&browser, title);
        let page = browser.page(&work.url(&format!("/{title}")));
        page.until("document.visibilityState === 'visible'");
        assert_eq!(page.eval(proof), true, "{title}");
        assert_eq!(work.count(&format!("/{title}")), 1, "{title}");
    }
    browser.close_with_a_text();
}
