//! Finds the article of a page, as `reader.js` does on Windows.

use std::rc::Rc;

use gtk::{gio, glib};
use serde_json::{Value, json};
use webkit::prelude::*;

use super::{
    filters::Filters,
    view::{View, WORLD},
    views::Page,
};
use crate::engine::view::Picture;

const LOOK_FOR: &str = concat!(
    include_str!("../../privacy/blocker/extension/has-article.js"),
    "\nhasArticle()"
);
const READ: &str = concat!(
    include_str!("../../privacy/blocker/extension/readability.js"),
    include_str!("../../privacy/blocker/extension/article.js")
);

/// Tells, once a page is there, whether it has an article.
pub fn watch(page: &Rc<Page>, filters: &Rc<Filters>) {
    let (opened, filters) = (Rc::downgrade(page), filters.clone());
    page.web.connect_load_changed(move |_, step| {
        let page = opened.upgrade();
        if let (webkit::LoadEvent::Finished, Some(page)) = (step, page) {
            let (tab, filters) = (page.id, filters.clone());
            run(&page, LOOK_FOR, move |found| {
                let is_readable = found == Value::Bool(true);
                filters
                    .send(&json!({ "event": "readable", "tab": tab, "isReadable": is_readable }));
            });
        }
    });
}

impl View {
    /// Only the words come: nothing here opens the file of a site apart from the browser.
    pub fn pictures(&self, _: Vec<String>, done: impl FnOnce(Vec<Option<Picture>>) + 'static) {
        done(Vec::new());
    }
}

/// Gives `send` the message that the browser expects.
pub fn read(page: &Rc<Page>, turn: Value, send: impl FnOnce(&Value) + 'static) {
    let tab = page.id;
    run(page, READ, move |article| {
        send(&json!({ "event": "article", "tab": tab, "turn": turn, "article": article }));
    });
}

fn run(page: &Rc<Page>, script: &str, done: impl FnOnce(Value) + 'static) {
    page.web.evaluate_javascript(
        script,
        Some(WORLD),
        None,
        gio::Cancellable::NONE,
        move |answer: Result<_, glib::Error>| {
            let text = answer.ok().and_then(|answer| answer.to_json(0));
            let value = text.and_then(|text| serde_json::from_str(&text).ok());
            done(value.unwrap_or_default());
        },
    );
}
