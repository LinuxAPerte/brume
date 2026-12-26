//! The picture of a page whose view was closed. It is on the screen as soon as the user comes back, until the
//! page itself is drawn where they left it.

use std::time::{Duration, Instant};

use super::{
    App,
    sleep::{Picture, Step},
    tab::{Tab, TabId},
};

pub(super) const RETURN_TIMER: usize = 11;
/// Time left to the engine to draw a page that is not shown.
const PATIENCE: Duration = Duration::from_secs(2);
/// Time left to a page that has arrived to be where the user was. It can be shorter than before.
const RETURN: u32 = 1500;

impl App {
    /// Asks for the picture of a page. Returns false when there is nothing more to wait for.
    pub(super) fn waits_for_picture(&mut self, id: TabId) -> bool {
        let queue = self.queue.clone();
        let Some(tab) = self.tabs.get_mut(id) else {
            return false;
        };
        if tab.sleep.picture.is_some() {
            return false;
        }
        if tab.preview.is_running() {
            return true;
        }
        if let Some(time) = tab.sleep.pictured {
            return time.elapsed() < PATIENCE;
        }
        let Some(view) = &tab.view else { return false };
        view.picture(false, move |picture| {
            queue.then(move |app| app.keep_picture(id, picture))
        });
        tab.sleep.pictured = Some(Instant::now());
        true
    }

    fn keep_picture(&mut self, id: TabId, picture: Option<Vec<u8>>) {
        let is_active = self.tabs.active_id() == Some(id);
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        if tab.sleep.pictured.is_none() {
            // The user came back meanwhile: the page is shown again, and now its scripts know it.
            if let (Some(view), true) = (&tab.view, is_active) {
                view.set_drawn(!self.layout.is_minimized);
            }
            return;
        }
        tab.sleep.picture = picture.map(|picture| Picture {
            url: tab.url.clone(),
            version: self.icons.set_picture(id, picture),
        });
        if tab.sleep.picture.is_none() {
            // The scripts run again: if the view stays, the page is looked at before the next try.
            tab.sleep.pictured = None;
        }
        self.ask_for_visits(id);
    }

    /// The user may be about to come back to a page whose view was closed: it is opened again at once. If
    /// they do not, it is closed again later.
    pub(super) fn approach_tab(&mut self, id: TabId) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        if tab.sleep.step == Step::Closed && tab.view.is_none() {
            tab.sleep.step = Step::Awake;
            tab.sleep.is_unseen = true;
            tab.sleep.hidden_since = Some(Instant::now());
            self.wake_tab(id);
        }
    }

    /// The page that takes the place of the picture on the screen is there, but not drawn yet.
    pub(super) fn wait_for_drawing(&mut self) {
        let is_waiting = |tab: &Tab| tab.painted && tab.sleep.picture.is_some();
        if self.tabs.active().is_some_and(is_waiting) {
            self.window.set_timer(RETURN_TIMER, RETURN);
        }
    }

    /// The page on the screen has arrived: it is shown even if it is not drawn where the user was.
    pub(super) fn show_drawn_page(&mut self) {
        self.window.stop_timer(RETURN_TIMER);
        if let Some(tab) = self.tabs.active().filter(|tab| tab.painted) {
            self.forget_picture(tab.id);
        }
    }

    /// Lets the page itself be seen.
    pub(super) fn forget_picture(&mut self, id: TabId) {
        self.icons.forget_picture(id);
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        tab.sleep.pictured = None;
        tab.preview.forget();
        if tab.sleep.picture.take().is_some() && self.tabs.active_id() == Some(id) {
            self.show_active_page();
        }
    }

    /// Goes back to the place where the user was, once the page is there again.
    pub(super) fn find_place_again(&mut self, id: TabId) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        let place = tab.sleep.place.take();
        if let (Some(place), Some(view)) = (place, &tab.view)
            && place.url == tab.url
        {
            let queue = self.queue.clone();
            view.scroll_to(place.x, place.y, move || {
                queue.then(move |app| app.forget_picture(id));
            });
            if tab.sleep.is_unseen {
                tab.sleep.place = Some(place);
            }
            self.wait_for_drawing();
        } else {
            self.forget_picture(id);
        }
    }
}
