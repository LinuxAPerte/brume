//! Shortcuts of Windows, the `.lnk` files.

use std::{
    ffi::OsString,
    io,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};

use windows::{
    Win32::{
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize, IPersistFile, STGM_READ,
        },
        UI::Shell::{
            IShellLinkW, SHCNE_ASSOCCHANGED, SHCNF_FLUSH, SHChangeNotify, SLGP_RAWPATH, ShellLink,
        },
    },
    core::{HSTRING, Interface, Result},
};

use super::command_line;

/// COM on the current thread, as long as this value exists.
struct Com;

impl Com {
    fn start() -> Result<Self> {
        // SAFETY: stopped once, by `drop`.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: COM was started by `start` on this thread, which `Com` cannot leave.
        unsafe { CoUninitialize() };
    }
}

pub struct Shortcut<'a> {
    pub target: &'a Path,
    pub arguments: &'a [String],
    /// Folder where the program starts.
    pub folder: &'a Path,
}

/// Creates the shortcut, or replaces it.
pub fn create(path: &Path, shortcut: &Shortcut) -> io::Result<()> {
    write(path, shortcut).map_err(io::Error::from)
}

/// Called once a shortcut came or went. Windows keeps the logo of a program, and the taskbar showed the one of the
/// version before an update. Naming the file is not enough: only this event makes it read the logo again.
pub fn tell_desktop(_path: &Path) {
    // SAFETY: this event has no item.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_FLUSH, None, None) };
}

fn write(path: &Path, shortcut: &Shortcut) -> Result<()> {
    let _com = Com::start()?;
    // SAFETY: every string is zero-terminated and outlives its call.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(shortcut.target.as_os_str()))?;
        link.SetArguments(&HSTRING::from(command_line::options(shortcut.arguments)))?;
        link.SetWorkingDirectory(&HSTRING::from(shortcut.folder.as_os_str()))?;
        link.cast::<IPersistFile>()?
            .Save(&HSTRING::from(path.as_os_str()), true)
    }
}

/// What a shortcut points to. Nothing is searched on the disk if the target is gone.
pub fn target(path: &Path) -> Result<PathBuf> {
    let _com = Com::start()?;
    let mut target = [0; 1024];
    // SAFETY: the path is zero-terminated, and the length of the buffer comes from the slice.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.cast::<IPersistFile>()?
            .Load(&HSTRING::from(path.as_os_str()), STGM_READ)?;
        link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
    }
    let end = target.iter().position(|&unit| unit == 0);
    Ok(OsString::from_wide(&target[..end.unwrap_or(target.len())]).into())
}
