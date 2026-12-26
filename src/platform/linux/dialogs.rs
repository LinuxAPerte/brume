//! Dialogs of the desktop: choosing a file, and the last message when the browser cannot start.

use std::{cell::Cell, path::PathBuf, rc::Rc};

use gtk::{gio, glib, prelude::*};

use super::window::Window;
use crate::platform::dialogs::FileDialog;

/// Shows the dialog above `owner` and calls `done` with `None` if cancelled.
// Its replacement needs a version of GTK that several distributions do not have yet.
#[allow(deprecated)]
pub fn ask(
    owner: &Window,
    dialog: FileDialog,
    done: impl FnOnce(Option<PathBuf>) + Send + 'static,
) {
    let action = match dialog {
        FileDialog::OpenHtml | FileDialog::OpenCsv | FileDialog::OpenImage => {
            gtk::FileChooserAction::Open
        }
        FileDialog::SaveHtml { .. } | FileDialog::SaveAny { .. } => gtk::FileChooserAction::Save,
        FileDialog::Folder => gtk::FileChooserAction::SelectFolder,
    };
    let chooser = gtk::FileChooserNative::new(None, Some(owner.raw()), action, None, None);
    chooser.set_modal(true);
    match &dialog {
        FileDialog::OpenHtml => chooser.add_filter(&filter("HTML", &["*.html", "*.htm"])),
        FileDialog::OpenCsv => chooser.add_filter(&filter("CSV", &["*.csv"])),
        FileDialog::OpenImage => chooser.add_filter(&filter(
            "PNG, JPEG, WebP",
            &["*.png", "*.jpg", "*.jpeg", "*.webp"],
        )),
        FileDialog::SaveHtml { name } => {
            chooser.add_filter(&filter("HTML", &["*.html", "*.htm"]));
            chooser.set_current_name(name);
        }
        FileDialog::SaveAny { folder, name } => {
            let _ = chooser.set_current_folder(Some(&gio::File::for_path(folder)));
            chooser.set_current_name(name);
        }
        FileDialog::Folder => {}
    }
    // Nothing else keeps the dialog alive until the answer.
    let kept = Cell::new(Some(chooser.clone()));
    let done = Cell::new(Some(done));
    chooser.connect_response(move |chooser, response| {
        let path = (response == gtk::ResponseType::Accept)
            .then(|| chooser.file())
            .flatten()
            .and_then(|file| file.path());
        kept.take();
        if let Some(done) = done.take() {
            done(path);
        }
    });
    chooser.show();
}

fn filter(name: &str, patterns: &[&str]) -> gtk::FileFilter {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some(name));
    for pattern in patterns {
        filter.add_pattern(pattern);
    }
    filter
}

/// Shows a message when the browser cannot go on, and waits until it is closed.
pub fn fatal(message: &str) {
    eprintln!("{message}");
    if gtk::init().is_err() {
        return;
    }
    let text = gtk::Label::builder()
        .label(message)
        .wrap(true)
        .max_width_chars(60)
        .selectable(true)
        .build();
    let close = gtk::Button::with_label("OK");
    close.set_halign(gtk::Align::End);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 24);
    for (margin, value) in [
        ("margin-top", 24),
        ("margin-bottom", 24),
        ("margin-start", 24),
        ("margin-end", 24),
    ] {
        content.set_property(margin, value);
    }
    content.append(&text);
    content.append(&close);
    let window = gtk::Window::builder()
        .title("Brume")
        .child(&content)
        .build();
    let is_open = Rc::new(Cell::new(true));
    let seen = is_open.clone();
    window.connect_close_request(move |_| {
        seen.set(false);
        glib::Propagation::Proceed
    });
    let shown = window.clone();
    close.connect_clicked(move |_| shown.close());
    window.present();
    close.grab_focus();
    while is_open.get() {
        glib::MainContext::default().iteration(true);
    }
}
