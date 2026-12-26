//! System dialogs. File dialogs run on their own thread, so that pages keep working meanwhile.

use std::{path::PathBuf, thread};

use windows::{
    Win32::{
        Foundation::HWND,
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize,
        },
        UI::{
            Shell::{
                Common::COMDLG_FILTERSPEC, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog,
                FileSaveDialog, IFileDialog, IShellItem, SHCreateItemFromParsingName,
                SIGDN_FILESYSPATH,
            },
            WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW},
        },
    },
    core::{PCWSTR, Result},
};

use super::text::{take, wide};
use crate::platform::{dialogs::FileDialog, window::Window};

/// Shows the dialog above `owner` and calls `done` on the dialog thread, with `None` if cancelled.
pub fn ask(
    owner: &Window,
    dialog: FileDialog,
    done: impl FnOnce(Option<PathBuf>) + Send + 'static,
) {
    let owner = owner.hwnd().0 as isize;
    thread::spawn(move || {
        // SAFETY: COM is started and stopped on this thread, around its only use.
        let path = unsafe {
            let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let path = show(HWND(owner as _), &dialog).ok();
            if started {
                CoUninitialize();
            }
            path
        };
        done(path);
    });
}

/// # Safety
/// COM must be initialised on the current thread.
unsafe fn show(owner: HWND, dialog: &FileDialog) -> Result<PathBuf> {
    let filter = match dialog {
        FileDialog::OpenHtml | FileDialog::SaveHtml { .. } => Some(["HTML", "*.html;*.htm"]),
        FileDialog::OpenCsv => Some(["CSV", "*.csv"]),
        FileDialog::OpenImage => Some(["PNG, JPEG, WebP", "*.png;*.jpg;*.jpeg;*.webp"]),
        _ => None,
    }
    .map(|texts| texts.map(wide));
    // SAFETY: every string passed below is zero-terminated and outlives the dialog.
    unsafe {
        let saves = matches!(
            dialog,
            FileDialog::SaveHtml { .. } | FileDialog::SaveAny { .. }
        );
        let class = if saves {
            &FileSaveDialog
        } else {
            &FileOpenDialog
        };
        let window: IFileDialog = CoCreateInstance(class, None, CLSCTX_INPROC_SERVER)?;
        let mut options = window.GetOptions()? | FOS_FORCEFILESYSTEM;
        if matches!(dialog, FileDialog::Folder) {
            options |= FOS_PICKFOLDERS;
        }
        window.SetOptions(options)?;
        if let Some([name, pattern]) = &filter {
            window.SetFileTypes(&[COMDLG_FILTERSPEC {
                pszName: PCWSTR(name.as_ptr()),
                pszSpec: PCWSTR(pattern.as_ptr()),
            }])?;
        }
        if let FileDialog::SaveHtml { name } | FileDialog::SaveAny { name, .. } = dialog {
            window.SetFileName(PCWSTR(wide(name).as_ptr()))?;
        }
        if let FileDialog::SaveHtml { .. } = dialog {
            window.SetDefaultExtension(PCWSTR(wide("html").as_ptr()))?;
        }
        if let FileDialog::SaveAny { folder, .. } = dialog {
            let folder = wide(&folder.to_string_lossy());
            let item: Result<IShellItem> =
                SHCreateItemFromParsingName(PCWSTR(folder.as_ptr()), None);
            if let Ok(item) = item {
                window.SetFolder(&item)?;
            }
        }
        window.Show(Some(owner))?;
        Ok(PathBuf::from(take(
            window.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?,
        )))
    }
}

/// For errors that prevent the interface from being shown.
pub fn fatal(message: &str) {
    let (title, message) = (wide("Brume"), wide(message));
    // SAFETY: both strings are zero-terminated and outlive the call.
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(message.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}
