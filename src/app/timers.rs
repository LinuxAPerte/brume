//! What each timer of the window is for.

use super::{
    App,
    blocking::{FILTER_TIMER, LINK_TIMER},
    lifecycle::{PROXY_TIMER, STOP_TIMER},
};

impl App {
    pub(super) fn timer(&mut self, id: usize) {
        match id {
            STOP_TIMER => self.engine_is_late(),
            PROXY_TIMER => self.check_proxy(),
            #[cfg(windows)]
            super::extensions::GUARD_TIMER => self.look_after_blocker(),
            #[cfg(windows)]
            super::extensions::DOUBT_TIMER => self.end_doubt(),
            #[cfg(windows)]
            super::extensions::SILENCE_TIMER => self.end_patience(),
            #[cfg(windows)]
            super::extensions::READING_TIMER => self.open_extension_again(),
            super::file_checks::HELD_TIMER => self.look_for_held_files(),
            super::helper::HELPER_TIMER => self.close_helper(),
            super::handover::HANDOVER_TIMER => self.end_handover(),
            super::sealing::LOOK_TIMER => self.end_looks(),
            super::exit::GOODBYE_TIMER => self.wait_for_goodbyes(),
            super::exit::TEXT_TIMER => self.texts_unseen(),
            FILTER_TIMER => {
                self.update_filters_if_due();
                self.look_for_version_if_due();
                #[cfg(windows)]
                self.update_extensions_if_due();
            }
            LINK_TIMER => {
                self.window.stop_timer(LINK_TIMER);
                self.blocker.look_again();
            }
            super::sleeping::SLEEP_TIMER => self.let_tabs_sleep(),
            super::early::EARLY_TIMER => self.forget_early_views(),
            super::early::LATE_TIMER => self.explain_wait(),
            super::session::SESSION_TIMER => self.write_session(),
            #[cfg(not(windows))]
            super::kept_cookies::COOKIES_TIMER => self.look_at_cookies(),
            super::veil::VEIL_TIMER => self.lift_veil(),
            super::graphics::COVER_TIMER => self.uncover(),
            super::picture::RETURN_TIMER => self.show_drawn_page(),
            _ => self.tab_timer(id),
        }
    }
}
