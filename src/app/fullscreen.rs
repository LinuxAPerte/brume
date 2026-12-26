//! Full screen, and the notice that tells who fills the screen and how to leave it. Without it, a
//! page could draw a false address bar.

use serde_json::{Value, json};
use url::Url;

use super::App;
use crate::{engine::view::View, privacy::site::site_of};

pub(super) const NOTICE_TIMER: usize = 4;
/// `ui/css/fullscreen.css` makes the notice fade just before its end.
const NOTICE_DURATION: u32 = 4000;

#[derive(Default)]
pub struct Notices {
    current: Option<Notice>,
    last_id: u32,
}

struct Notice {
    id: u32,
    by_page: bool,
    site: Option<String>,
    /// The interface is ready for it and goes above the page. The time starts here: a page that keeps
    /// the computer busy must not make the notice end before it is seen.
    is_shown: bool,
}

impl Notices {
    pub fn is_shown(&self) -> bool {
        self.current.as_ref().is_some_and(|notice| notice.is_shown)
    }

    pub fn state(&self) -> Option<Value> {
        self.current.as_ref().map(|notice| {
            json!({
                "id": notice.id,
                "byPage": notice.by_page,
                "site": notice.site,
                "isShown": notice.is_shown,
            })
        })
    }
}

impl App {
    pub(super) fn is_fullscreen(&self) -> bool {
        self.layout.page_fullscreen || self.layout.user_fullscreen
    }

    pub(super) fn toggle_fullscreen(&mut self) {
        self.layout.user_fullscreen = !self.is_fullscreen();
        self.end_page_fullscreen();
        self.apply_fullscreen();
    }

    /// Escape was pressed. The engine lets a page keep this key for itself, but the notice says that
    /// it always works.
    pub(super) fn escape_fullscreen(&mut self) {
        if self.layout.page_fullscreen && !self.layout.overlay {
            self.end_page_fullscreen();
            self.apply_fullscreen();
        }
    }

    fn end_page_fullscreen(&mut self) {
        if self.layout.page_fullscreen
            && let Some(view) = self.tabs.active().and_then(|tab| tab.view.as_ref())
        {
            view.exit_fullscreen();
        }
        self.layout.page_fullscreen = false;
    }

    pub(super) fn apply_fullscreen(&mut self) {
        self.window.set_fullscreen(self.is_fullscreen());
        self.place_views();
        if self.is_fullscreen() {
            self.show_notice();
            // The address bar is no longer visible.
            if self.layout.focused && !self.layout.overlay {
                self.focus_view();
            }
        } else {
            self.end_notice();
        }
    }

    fn show_notice(&mut self) {
        let by_page = self.layout.page_fullscreen;
        // The address of the tab may be one that is still being opened.
        let shown = self
            .tabs
            .active()
            .and_then(|tab| tab.view.as_ref())
            .and_then(View::url);
        let notices = &mut self.layout.notices;
        notices.last_id += 1;
        notices.current = Some(Notice {
            id: notices.last_id,
            by_page,
            site: shown
                .filter(|_| by_page)
                .and_then(|url| site_of(&Url::parse(&url).ok()?)),
            is_shown: false,
        });
        self.window.stop_timer(NOTICE_TIMER);
        self.order_views();
    }

    pub(super) fn notice_ready(&mut self, id: u32) {
        let notice = self.layout.notices.current.as_mut();
        if let Some(notice) = notice.filter(|notice| notice.id == id) {
            notice.is_shown = true;
            self.window.set_timer(NOTICE_TIMER, NOTICE_DURATION);
            self.order_views();
        }
    }

    pub(super) fn end_notice(&mut self) {
        self.window.stop_timer(NOTICE_TIMER);
        self.layout.notices.current = None;
        self.order_views();
    }
}
