//! Writing in a page. The clipboard belongs to the person who runs the tests: what it gives comes here by a drop, which the
//! editor of the engine handles in the same way.

use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    harness::{devtools::Page as View, profile::Profile, wait_until},
    sealed::type_in,
    server::{Answer::*, Site},
    settings_pages::in_each_style,
};

const EDITOR: &str =
    "<title>E</title><meta charset=utf-8><textarea id=long rows=6 cols=60></textarea>
    <div id=rich contenteditable style='border:1px solid;width:400px;min-height:120px'></div>
    <script>rich.addEventListener('drop', async (event) => {
      const [image] = event.dataTransfer.files;
      if (!image) return;
      event.preventDefault();
      const shown = new Image();
      shown.src = URL.createObjectURL(image);
      await shown.decode();
      rich.append(shown);
    })</script>";
const LETTERS: &str = "Déjà vu : cœur, Noël, ça, où, « été », 10 €… 👩🏽‍💻🇫🇷🎉 ";

fn drop_on(view: &View, selector: &str, data: serde_json::Value) {
    let place = view.eval(&format!(
        "(({{ x, y }}) => [x + 20, y + 20])(document.querySelector('{selector}').getBoundingClientRect())"
    ));
    for kind in ["dragEnter", "dragOver", "drop"] {
        let event = json!({ "type": kind, "x": place[0], "y": place[1], "data": data });
        view.call("Input.dispatchDragEvent", event);
    }
}

#[test]
fn a_long_text_keeps_its_letters_its_shape_and_its_images() {
    let site = Site::start(&[("/", Page(EDITOR))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_at(&site.url("/"));
    let view = browser.loaded(&site.url("/"));

    let long = LETTERS.repeat(200);
    view.click("#long");
    view.type_text(&long);
    assert_eq!(view.eval("long.value"), json!(long));

    type_in(&view, "#rich", LETTERS);
    // Two keys make one letter, as `^` then `e`.
    view.call(
        "Input.imeSetComposition",
        json!({ "text": "^", "selectionStart": 1, "selectionEnd": 1 }),
    );
    view.type_text("ê");
    let html = "<b>Titre</b><ul><li>un</li><li>deux</li></ul><a href='https://a.test/'>lien</a>";
    let items = json!([{ "mimeType": "text/html", "data": html }]);
    drop_on(
        &view,
        "#rich",
        json!({ "items": items, "dragOperationsMask": 1 }),
    );
    view.until("rich.querySelectorAll('li').length === 2");
    assert_eq!(
        view.eval("[rich.querySelector('b, span')?.textContent, rich.querySelector('a').href]"),
        json!(["Titre", "https://a.test/"])
    );
    assert!(view.eval("rich.innerText").as_str().unwrap().contains('ê'));

    let image = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icons/64.png");
    drop_on(
        &view,
        "#rich",
        json!({ "items": [], "files": [image], "dragOperationsMask": 1 }),
    );
    view.until("rich.querySelector('img')?.naturalWidth === 64");
    browser.close_anyway();
}

#[test]
fn a_wrong_word_is_put_right_with_a_right_click() {
    // Windows has the dictionaries of its own languages only. The wrong word is in the middle.
    let page = "<!doctype html><title>N</title><textarea id=note rows=1 cols=70 style='text-align:center'></textarea>";
    let site = Site::start(&[("/", Page(page))]);
    for settings in in_each_style(json!({ "language": "french" })) {
        let profile = Profile::new("", settings);
        let browser = profile.start_at(&site.url("/"));
        let view = browser.loaded(&site.url("/"));
        let interface = browser.interface();
        wait_until("the words that Windows proposes", || {
            // The engine loads the dictionary at the first words, and only looks at those typed after that.
            view.eval("note.value = '', note.focus()");
            for word in "Nous parlons de la reunnion de lundi matin.".split_inclusive(' ') {
                view.type_text(word);
                thread::sleep(Duration::from_millis(50));
            }
            thread::sleep(Duration::from_millis(500));
            view.right_click("#note");
            browser.until("S.menu && document.querySelector('.menu-item')");
            let is_there =
                interface.eval("document.querySelector('.menu-item').textContent === 'réunion'");
            if is_there != true {
                browser.send("menu", json!({ "command": null }));
                browser.until("!S.menu");
            }
            is_there == true
        });
        interface.click(".menu-item");
        view.until("note.value === 'Nous parlons de la réunion de lundi matin.'");
        browser.until("!S.menu");
        browser.close_with_a_text();
    }
}
