//! A picture of the page, that the user copies or keeps: what they see, the whole page, or a part of it.

mod pixels;

use std::{fs, thread};

use serde::Deserialize;
use serde_json::{Value, json};

use self::pixels::Pixels;
use super::{App, free_path::free_path};
use crate::{engine::view, platform::clipboard, privacy::site::site_of};

/// A part of the picture: left, top, width and height, in its own points.
type Area = [u32; 4];

#[derive(Deserialize)]
#[serde(
    tag = "cmd",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
#[expect(
    clippy::enum_variant_names,
    reason = "they are the names of the commands"
)]
pub enum CaptureCommand {
    TakeCapture {
        is_whole: bool,
    },
    CopyCapture {
        area: Option<Area>,
    },
    /// `moment` is the date and the hour, for the name of the file.
    SaveCapture {
        area: Option<Area>,
        moment: String,
    },
    ForgetCapture,
}

#[derive(Default)]
pub struct Capture {
    /// Another one for each question to the engine: only the answer to the last one counts.
    version: u32,
    is_whole: bool,
    is_cut: bool,
    is_there: bool,
    site: String,
}

impl Capture {
    fn state(&self) -> Value {
        json!({
            "version": self.is_there.then_some(self.version),
            "isWhole": self.is_whole,
            "isCut": self.is_cut,
        })
    }
}

impl App {
    pub(super) fn capture_state(&self) -> Option<Value> {
        self.capture.as_ref().map(Capture::state)
    }

    pub(super) fn capture_page(&mut self) {
        if self.tabs.active().is_some_and(|tab| tab.shows_page()) {
            self.take_capture(false);
            self.open_panel("capture");
        }
    }

    pub(super) fn capture_command(&mut self, command: CaptureCommand) {
        match command {
            CaptureCommand::TakeCapture { is_whole } => self.take_capture(is_whole),
            CaptureCommand::ForgetCapture => self.forget_capture(),
            CaptureCommand::CopyCapture { area } => self.use_capture(area, |app, pixels| {
                let is_copied = pixels.is_some_and(|it| {
                    clipboard::copy_picture(&it.png, it.width, it.height, &it.colors).is_ok()
                });
                app.toast(if is_copied {
                    "capture-copied"
                } else {
                    "capture-failed"
                });
            }),
            CaptureCommand::SaveCapture { area, moment } => self.save_capture(area, &moment),
        }
    }

    fn take_capture(&mut self, is_whole: bool) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let Some(view) = &tab.view else { return };
        let site = url::Url::parse(&tab.url).ok();
        let site = site.and_then(|url| site_of(&url)).unwrap_or_default();
        self.captures += 1;
        let version = self.captures;
        let queue = self.queue.clone();
        view.capture(is_whole, move |picture| {
            queue.then(move |app| app.keep_capture(version, picture));
        });
        self.icons.set_capture(None);
        self.capture = Some(Capture {
            version,
            is_whole,
            site,
            ..Capture::default()
        });
    }

    fn keep_capture(&mut self, version: u32, picture: Option<view::Capture>) {
        let Some(capture) = self.capture.as_mut().filter(|it| it.version == version) else {
            return;
        };
        let Some(picture) = picture else {
            self.forget_capture();
            return self.toast("capture-failed");
        };
        capture.is_there = true;
        capture.is_cut = picture.is_cut;
        self.icons.set_capture(Some(picture.png));
    }

    pub(super) fn forget_capture(&mut self) {
        self.capture = None;
        self.icons.set_capture(None);
    }

    /// A long page takes a while: the picture is cut apart from the interface.
    fn use_capture(
        &mut self,
        area: Option<Area>,
        done: impl FnOnce(&mut App, Option<Pixels>) + Send + 'static,
    ) {
        let Some(png) = self.icons.capture() else {
            return;
        };
        let remote = self.queue.remote();
        thread::spawn(move || {
            let pixels = Pixels::read(&png, area);
            remote.run(move |app| done(app, pixels));
        });
        self.forget_capture();
    }

    fn save_capture(&mut self, area: Option<Area>, moment: &str) {
        let is_plain = |letter: char| letter.is_ascii_digit() || " -.".contains(letter);
        let site = self
            .capture
            .as_ref()
            .map(|capture| capture.site.replace(':', ""));
        let Some(folder) = self.download_folder() else {
            return self.toast("capture-failed");
        };
        let moment: String = moment.chars().filter(|it| is_plain(*it)).collect();
        let name = format!("Capture {} {moment}.png", site.unwrap_or_default());
        self.use_capture(area, move |app, pixels| {
            let path = free_path(&folder, &name, |path| path.exists());
            let written = pixels.and_then(|pixels| fs::write(path, pixels.png).ok());
            app.toast(if written.is_some() {
                "capture-saved"
            } else {
                "capture-failed"
            });
        });
    }
}
