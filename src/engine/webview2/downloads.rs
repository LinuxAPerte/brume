//! Files being downloaded.

use std::{
    path::{Path, PathBuf},
    rc::Rc,
};

use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{Interface, PCWSTR, Result};

use super::view::View;
use crate::{
    engine::{ViewClient, ViewEvent, downloads::DownloadState},
    platform::text::wide,
};

/// The engine saves nothing when a path is written with `/`, which Windows accepts everywhere else.
fn path_for_engine(path: &Path) -> Vec<u16> {
    wide(&path.to_string_lossy().replace('/', "\\"))
}

impl View {
    /// Folder that the engine uses before Brume gives it the path of a file. Applies to every view of
    /// the same profile.
    pub fn set_download_folder(&self, folder: &Path) {
        let folder = path_for_engine(folder);
        // SAFETY: `folder` is zero-terminated and copied by the call.
        let _ = unsafe {
            self.raw()
                .cast::<ICoreWebView2_13>()
                .and_then(|view| view.Profile())
                .and_then(|profile| profile.SetDefaultDownloadFolderPath(PCWSTR(folder.as_ptr())))
        };
    }
}

/// # Safety
/// Must be called on the thread that created the view. The handlers are kept alive by the view.
pub(super) unsafe fn listen(view: &ICoreWebView2, client: &Rc<dyn ViewClient>) -> Result<()> {
    let mut token = 0;
    let c = client.clone();
    let starting = DownloadStartingEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        c.event(ViewEvent::Download(DownloadRequest::new(&args)?));
        Ok(())
    }));
    let c = client.clone();
    let checking = SaveFileSecurityCheckStartingEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        c.event(ViewEvent::FileCheck(FileCheck::new(&args)?));
        Ok(())
    }));
    // SAFETY: guaranteed by the caller.
    unsafe {
        view.cast::<ICoreWebView2_4>()?
            .add_DownloadStarting(&starting, &mut token)?;
        // Older engines do not have it, but can still show pages.
        if let Ok(view) = view.cast::<ICoreWebView2_26>() {
            view.add_SaveFileSecurityCheckStarting(&checking, &mut token)?;
        }
    }
    Ok(())
}

/// The engine is about to save a file, and asks whether its type is accepted. Without an answer it
/// applies its own rules, and holds some files back without saying so.
pub struct FileCheck {
    pub path: PathBuf,
    args: ICoreWebView2SaveFileSecurityCheckStartingEventArgs,
    deferral: ICoreWebView2Deferral,
}

impl FileCheck {
    fn new(args: &ICoreWebView2SaveFileSecurityCheckStartingEventArgs) -> Result<Self> {
        Ok(Self {
            path: text!(args, FilePath)?.into(),
            args: args.clone(),
            // SAFETY: completed when dropped.
            deferral: unsafe { args.GetDeferral()? },
        })
    }

    /// Saves the file whatever its type is.
    pub fn accept(self) {
        // SAFETY: plain setter on an object kept alive by its deferral. If it fails, the engine holds
        // the file back.
        let _ = unsafe { self.args.SetSuppressDefaultPolicy(true) };
    }
}

impl Drop for FileCheck {
    fn drop(&mut self) {
        // SAFETY: the deferral is completed once. If the view is gone, the call only fails.
        let _ = unsafe { self.deferral.Complete() };
    }
}

/// A download about to start. Dropping it cancels the download.
pub struct DownloadRequest {
    pub url: String,
    /// Path proposed by the engine.
    pub path: PathBuf,
    args: ICoreWebView2DownloadStartingEventArgs,
    deferral: ICoreWebView2Deferral,
    accepted: bool,
}

impl DownloadRequest {
    pub(super) fn new(args: &ICoreWebView2DownloadStartingEventArgs) -> Result<Self> {
        // SAFETY: plain calls on live objects; the deferral is completed when dropped.
        unsafe {
            // Hides the window of the engine: the interface shows the downloads.
            args.SetHandled(true)?;
            Ok(Self {
                url: text!(args.DownloadOperation()?, Uri)?,
                path: text!(args, ResultFilePath)?.into(),
                args: args.clone(),
                deferral: args.GetDeferral()?,
                accepted: false,
            })
        }
    }

    /// More than nothing when the engine resumes a download.
    pub fn received(&self) -> u64 {
        // SAFETY: plain getter on a live object.
        unsafe { self.args.DownloadOperation() }
            .map_or(0, |operation| Download(operation).received())
    }

    /// Starts the download to `path`. `changed` is called when its progress or state changes.
    pub fn accept(mut self, path: &Path, changed: Rc<dyn Fn()>) -> Result<Download> {
        let path = path_for_engine(path);
        // SAFETY: `path` is zero-terminated and copied by the call.
        unsafe { self.args.SetResultFilePath(PCWSTR(path.as_ptr()))? };
        let download = self.watch(changed)?;
        self.accepted = true;
        Ok(download)
    }

    /// Cancels the download. `changed` is called when the engine has done it.
    pub fn refuse(self, changed: Rc<dyn Fn()>) -> Result<Download> {
        self.watch(changed)
    }

    fn watch(&self, changed: Rc<dyn Fn()>) -> Result<Download> {
        // SAFETY: the handlers are kept alive by the operation.
        unsafe {
            let operation = self.args.DownloadOperation()?;
            let mut token = 0;
            let progress = changed.clone();
            operation.add_BytesReceivedChanged(
                &BytesReceivedChangedEventHandler::create(Box::new(move |_, _| {
                    progress();
                    Ok(())
                })),
                &mut token,
            )?;
            operation.add_StateChanged(
                &StateChangedEventHandler::create(Box::new(move |_, _| {
                    changed();
                    Ok(())
                })),
                &mut token,
            )?;
            Ok(Download(operation))
        }
    }
}

impl Drop for DownloadRequest {
    fn drop(&mut self) {
        // SAFETY: the deferral is completed once.
        unsafe {
            if !self.accepted {
                let _ = self.args.SetCancel(true);
            }
            let _ = self.deferral.Complete();
        }
    }
}

pub struct Download(ICoreWebView2DownloadOperation);

impl Download {
    pub fn received(&self) -> u64 {
        value!(self.0, BytesReceived).unwrap_or(0).max(0) as u64
    }

    /// Size announced by the server.
    pub fn total(&self) -> Option<u64> {
        value!(self.0, TotalBytesToReceive)
            .ok()
            .and_then(|size: i64| u64::try_from(size).ok())
            // The engine says 0 when there is none.
            .filter(|&size| size > 0)
    }

    /// The engine judges the end of a file by itself.
    pub fn is_end_known(&self) -> bool {
        true
    }

    pub fn can_resume(&self) -> bool {
        flag!(self.0, CanResume).unwrap_or(false)
    }

    pub fn state(&self) -> DownloadState {
        match value!(self.0, State) {
            Ok(COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS) => DownloadState::Running,
            Ok(COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED) => DownloadState::Done,
            _ => match value!(self.0, InterruptReason) {
                Ok(COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED) => DownloadState::Paused,
                Ok(
                    COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED
                    | COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_SHUTDOWN,
                ) => DownloadState::Cancelled,
                Ok(
                    COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_FAILED
                    | COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_ACCESS_DENIED
                    | COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_NO_SPACE
                    | COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_NAME_TOO_LONG
                    | COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_TOO_LARGE,
                ) => DownloadState::DiskError,
                _ => DownloadState::Failed,
            },
        }
    }

    pub fn pause(&self) {
        // SAFETY: plain call on a live object.
        let _ = unsafe { self.0.Pause() };
    }

    pub fn resume(&self) {
        // SAFETY: plain call on a live object.
        let _ = unsafe { self.0.Resume() };
    }

    pub fn cancel(&self) {
        // SAFETY: plain call on a live object.
        let _ = unsafe { self.0.Cancel() };
    }
}
