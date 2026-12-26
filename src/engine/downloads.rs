//! Files being downloaded.

pub use super::backend::downloads::{Download, DownloadRequest, FileCheck};

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DownloadState {
    Running,
    #[cfg_attr(
        target_os = "linux",
        expect(dead_code, reason = "WebKitGTK cannot pause a download")
    )]
    Paused,
    /// The user must accept or refuse this type of file.
    Dangerous,
    /// Everything was received, but the engine does not finish the download.
    Held,
    Done,
    /// Refused by the user after its arrival.
    Deleted,
    Cancelled,
    /// Stopped by the network or the server.
    Failed,
    /// The file could not be written.
    DiskError,
}
