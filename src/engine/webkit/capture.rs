//! The picture of a page that the user asks for.

use gtk::{gio, prelude::*};
use webkit::prelude::*;

use super::view::View;
use crate::engine::view::Capture;

impl View {
    /// What the user sees, or the whole page.
    pub fn capture(&self, is_whole: bool, done: impl FnOnce(Option<Capture>) + 'static) {
        let Some(web) = self.web() else {
            return done(None);
        };
        let region = if is_whole {
            webkit::SnapshotRegion::FullDocument
        } else {
            webkit::SnapshotRegion::Visible
        };
        web.snapshot(
            region,
            webkit::SnapshotOptions::empty(),
            gio::Cancellable::NONE,
            |picture| {
                done(picture.ok().map(|picture| Capture {
                    png: picture.save_to_png_bytes().to_vec(),
                    is_cut: false,
                }));
            },
        );
    }
}
