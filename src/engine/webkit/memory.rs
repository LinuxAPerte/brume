//! What the engine can do for the pages that are put away to save memory, and brought back later.

use std::{cell::Cell, collections::HashMap};

use gtk::{gdk, gio};
use serde_json::json;
use webkit::prelude::*;

use super::{
    environment::Environment,
    view::{View, WORLD},
};
use crate::{
    engine::view::{SCROLL_SCRIPT, STORAGE_SCRIPT, Visit, Visits},
    platform::{Error, Result},
};

impl Environment {
    /// WebKit does not say which process holds which page.
    pub fn weigh_pages(&self, done: impl FnOnce(HashMap<u32, u64>) + 'static) {
        done(HashMap::new());
    }
}

impl View {
    pub fn frame_number(&self) -> Option<u32> {
        None
    }

    /// WebKit already lowers the memory of the pages that are not shown.
    pub fn set_light(&self, _is_light: bool) {}

    /// WebKit slows a hidden page down, but offers nothing to stop it.
    pub fn suspend(&self, _done: impl FnOnce(bool) + 'static) -> Result<()> {
        Err(Error::new("a page cannot be stopped on Linux"))
    }

    pub fn resume(&self) {}

    /// Pages that this view can go back and forward to, with the current one.
    pub fn visits(&self, done: impl FnOnce(Option<Visits>) + 'static) {
        done(self.web().and_then(|web| {
            let list = web.back_forward_list()?;
            let visit = |page: &webkit::BackForwardListItem| Visit {
                address: page.original_uri().map(String::from).unwrap_or_default(),
                title: page.title().map(String::from).unwrap_or_default(),
            };
            // The nearest page comes first.
            let mut pages: Vec<_> = list.back_list().iter().map(visit).collect();
            pages.reverse();
            let current = pages.len();
            pages.push(visit(&list.current_item()?));
            pages.extend(list.forward_list().iter().map(visit));
            Some(Visits { pages, current })
        }));
    }

    /// Opens a page whose view was closed, and first gives back to its site what it kept for this tab only.
    /// `storage` is a list of names and values, in JSON.
    pub fn open_again(&self, url: &str, storage: &str) -> Result<()> {
        self.prepare_page();
        let web = self.web().ok_or_else(Error::empty)?;
        let contents = web.user_content_manager().ok_or_else(Error::empty)?;
        let script = webkit::UserScript::for_world(
            &format!("({STORAGE_SCRIPT})({}, {storage})", json!(url)),
            webkit::UserContentInjectedFrames::TopFrame,
            webkit::UserScriptInjectionTime::Start,
            WORLD,
            &[],
            &[],
        );
        contents.add_script(&script);
        // The next pages must not receive it.
        let script = Cell::new(Some(script));
        web.connect_load_changed(move |web, step| {
            if step == webkit::LoadEvent::Finished
                && let Some(script) = script.take()
                && let Some(contents) = web.user_content_manager()
            {
                contents.remove_script(&script);
            }
        });
        self.navigate(url)
    }

    /// Takes a picture of a page that is not shown. The page is not told: its scripts still know that it is hidden.
    pub fn picture(&self, _is_shown: bool, done: impl FnOnce(Option<Vec<u8>>) + 'static) {
        let Some(web) = self.web() else {
            return done(None);
        };
        web.snapshot(
            webkit::SnapshotRegion::Visible,
            webkit::SnapshotOptions::empty(),
            gio::Cancellable::NONE,
            |picture| done(picture.ok().and_then(|picture| jpeg(&picture))),
        );
    }

    /// The scripts were never stopped.
    pub fn run_scripts(&self) {}

    /// Puts a page back where the user left it, as soon as it is long enough. `done` is called once it is drawn.
    pub fn scroll_to(&self, x: f64, y: f64, done: impl FnOnce() + 'static) {
        let Some(web) = self.web() else { return };
        web.call_async_javascript_function(
            &format!("return ({SCROLL_SCRIPT})({x}, {y})"),
            None,
            Some(WORLD),
            None,
            gio::Cancellable::NONE,
            |_| done(),
        );
    }
}

fn jpeg(picture: &gdk::Texture) -> Option<Vec<u8>> {
    gdk::pixbuf_get_from_texture(picture)?
        .save_to_bufferv("jpeg", &[("quality", "80")])
        .ok()
}
