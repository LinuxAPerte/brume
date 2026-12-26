//! The reports that the engine writes on the disk when one of its processes crashes, even when none is
//! sent. They hold a part of its memory: what a page shows, what was typed there, a password.

use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::core::{Interface, Result};

/// The engine can still hold the report that it has just written.
const ATTEMPTS: u32 = 20;
const PAUSE: Duration = Duration::from_millis(250);

pub fn folder(environment: &ICoreWebView2Environment) -> Result<PathBuf> {
    let environment: ICoreWebView2Environment11 = environment.cast()?;
    Ok(text!(environment, FailureReportFolderPath)?.into())
}

/// Deletes the reports without waiting for the end of the session, which erases them anyway.
pub fn erase(folder: PathBuf) {
    thread::spawn(move || {
        for _ in 0..ATTEMPTS {
            if is_emptied(&folder) {
                break;
            }
            thread::sleep(PAUSE);
        }
    });
}

fn is_emptied(folder: &Path) -> bool {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| fs::remove_file(entry.path()).is_err())
        .count()
        == 0
}
