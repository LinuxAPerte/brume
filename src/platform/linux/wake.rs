//! Wakes the main thread when something was added to one of its queues.

use std::sync::atomic::{AtomicBool, Ordering};

use gtk::glib;

use super::window;
use crate::platform::window::WindowEvent;

static IS_ASKED: AtomicBool = AtomicBool::new(false);

/// Can be moved to a worker thread.
#[derive(Clone, Copy)]
pub struct Waker(());

impl Waker {
    pub(super) fn new() -> Self {
        Self(())
    }

    pub fn wake(self) {
        if !IS_ASKED.swap(true, Ordering::AcqRel) {
            on_main_thread(|| {
                IS_ASKED.store(false, Ordering::Release);
                window::emit(WindowEvent::Wake);
            });
        }
    }
}

/// Runs `work` in the main loop, never at once, and before the drawing of the window.
pub(super) fn on_main_thread(work: impl FnOnce() + Send + 'static) {
    let mut work = Some(work);
    glib::idle_source_new(Some("brume"), glib::Priority::DEFAULT, move || {
        if let Some(work) = work.take() {
            work();
        }
        glib::ControlFlow::Break
    })
    .attach(None);
}
