//! Small looks at the open pages, for the view of every tab and the list of a group. A tab whose page was closed has its
//! picture already.

use std::time::{Duration, Instant};

use super::{App, sleep::Step, tab::TabId};

/// Time left to the engine to draw a page.
const PATIENCE: Duration = Duration::from_secs(2);
/// A page can have changed since.
const FRESH: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct Preview {
    url: String,
    version: Option<u32>,
    asked: Option<Instant>,
    is_running: bool,
}

impl Preview {
    /// The engine holds the page: its scripts do not run.
    pub fn is_running(&self) -> bool {
        self.is_running && self.asked.is_some_and(|time| time.elapsed() < PATIENCE)
    }

    pub fn of(&self, url: &str) -> Option<u32> {
        self.version.filter(|_| self.url == url)
    }

    pub fn forget(&mut self) {
        self.version = None;
    }
}

impl App {
    /// One page at a time, and only while somebody looks.
    pub(super) fn draw_next_preview(&mut self) {
        let active = self.tabs.active_id();
        let mut wanted = self.tabs.iter().filter(|tab| {
            let is_fresh = |time: Instant| time.elapsed() < FRESH && tab.preview.url == tab.url;
            tab.shows_page()
                && tab.view.is_some()
                && tab.sleep.step < Step::Suspended
                && tab.sleep.pictured.is_none()
                && (!tab.playing || active == Some(tab.id))
                && !tab.preview.asked.is_some_and(is_fresh)
                && !self.veils(tab)
        });
        let Some(id) = wanted.next().map(|tab| tab.id) else {
            return;
        };
        drop(wanted);
        let is_shown = active == Some(id);
        let queue = self.queue.clone();
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        tab.preview.asked = Some(Instant::now());
        tab.preview.is_running = true;
        tab.preview.url.clone_from(&tab.url);
        if let Some(view) = &tab.view {
            view.picture(is_shown, move |picture| {
                queue.then(move |app| app.keep_preview(id, is_shown, picture));
            });
        }
    }

    fn keep_preview(&mut self, id: TabId, was_shown: bool, picture: Option<Vec<u8>>) {
        let is_active = self.tabs.active_id() == Some(id);
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.preview.is_running = false;
            // The user came to it meanwhile.
            if let (Some(view), true, false) = (&tab.view, is_active, was_shown) {
                view.set_drawn(!self.layout.is_minimized);
            }
            if let Some(picture) = picture.filter(|_| tab.sleep.picture.is_none()) {
                tab.preview.version = Some(self.icons.set_picture(id, picture));
            }
        }
        let native = self.native.as_ref();
        if self.layout.overlay || native.is_some_and(|native| native.bars.shows_other_pages()) {
            self.draw_next_preview();
        }
    }
}
