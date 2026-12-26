//! Folders and language of the user.

use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};

use windows::{
    Win32::{
        Globalization::GetUserDefaultUILanguage,
        System::{
            Com::CoTaskMemFree, SystemInformation::GetSystemDirectoryW, SystemServices::LANG_FRENCH,
        },
        UI::Shell::{
            FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, KF_FLAG_DEFAULT,
            SHGetKnownFolderPath,
        },
    },
    core::GUID,
};

/// Whether Windows is shown in French.
pub fn speaks_french() -> bool {
    const PRIMARY_LANGUAGE: u16 = 0x3ff;
    // SAFETY: the call has no parameter and always succeeds.
    let language = unsafe { GetUserDefaultUILanguage() };
    u32::from(language & PRIMARY_LANGUAGE) == LANG_FRENCH
}

pub fn local_data() -> Option<PathBuf> {
    known_folder(&FOLDERID_LocalAppData)
}

/// The folder of the Start menu that belongs to the user.
pub fn start_menu() -> Option<PathBuf> {
    known_folder(&FOLDERID_Programs)
}

pub fn desktop() -> Option<PathBuf> {
    known_folder(&FOLDERID_Desktop)
}

/// Windows shows the desktop to everyone.
pub fn has_desktop_shortcuts() -> bool {
    true
}

/// `System32`, where the programs of Windows are.
pub fn system() -> Option<PathBuf> {
    let mut path = [0; 260];
    // SAFETY: the length of the buffer comes from the slice.
    let length = unsafe { GetSystemDirectoryW(Some(&mut path)) } as usize;
    let path = path.get(..length).filter(|path| !path.is_empty())?;
    Some(OsString::from_wide(path).into())
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: the returned string is copied, then freed as documented.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let copy = OsString::from_wide(path.as_wide());
        CoTaskMemFree(Some(path.as_ptr().cast()));
        Some(copy.into())
    }
}
