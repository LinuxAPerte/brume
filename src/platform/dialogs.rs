//! System dialogs.

use std::path::PathBuf;

pub use super::system::dialogs::{ask, fatal};

pub enum FileDialog {
    OpenHtml,
    OpenCsv,
    OpenImage,
    SaveHtml { name: String },
    SaveAny { folder: PathBuf, name: String },
    Folder,
}
