//! Known folders, default applications, system colours and language.

use std::{
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use brume_native::Contrast;
use windows::{
    Win32::{
        Globalization::GetUserDefaultUILanguage,
        Graphics::Gdi::{
            COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_HOTLIGHT, COLOR_WINDOW, COLOR_WINDOWTEXT,
            GetSysColor,
        },
        System::{
            Com::CoTaskMemFree,
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
            SystemServices::LANG_FRENCH,
        },
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            Shell::{
                FOLDERID_Downloads, FOLDERID_Fonts, FOLDERID_LocalAppData, FOLDERID_RoamingAppData,
                ILCreateFromPathW, ILFree, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
                SHOpenFolderAndSelectItems, ShellExecuteW,
            },
            WindowsAndMessaging::{
                SPI_GETCLIENTAREAANIMATION, SPI_GETHIGHCONTRAST, SW_SHOWNORMAL,
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
            },
        },
    },
    core::{BOOL, GUID, PCWSTR, w},
};

use super::text::wide;

/// Whether Windows is shown in French, the only other language of the browser.
pub fn speaks_french() -> bool {
    const PRIMARY_LANGUAGE: u16 = 0x3ff;
    // SAFETY: the call has no parameter and always succeeds.
    let language = unsafe { GetUserDefaultUILanguage() };
    u32::from(language & PRIMARY_LANGUAGE) == LANG_FRENCH
}

pub fn local_data_folder() -> Option<PathBuf> {
    known_folder(&FOLDERID_LocalAppData)
}

pub fn roaming_data_folder() -> Option<PathBuf> {
    known_folder(&FOLDERID_RoamingAppData)
}

pub fn downloads_folder() -> Option<PathBuf> {
    known_folder(&FOLDERID_Downloads)
}

/// The font of the system: one file with every weight, or one for the usual letters and one for the bold ones before
/// Windows 11.
pub fn letters() -> &'static [Vec<u8>] {
    static LETTERS: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
    LETTERS.get_or_init(|| {
        let Some(folder) = known_folder(&FOLDERID_Fonts) else {
            return Vec::new();
        };
        let read = |name: &str| std::fs::read(folder.join(name)).ok();
        if let Some(font) = read("SegUIVar.ttf") {
            return vec![font];
        }
        ["segoeui.ttf", "seguisb.ttf"]
            .into_iter()
            .map_while(read)
            .collect()
    })
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: the returned string is copied, then freed as documented.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let copy = std::ffi::OsString::from_wide(path.as_wide());
        CoTaskMemFree(Some(path.as_ptr().cast()));
        Some(copy.into())
    }
}

/// Opens a file with its default application.
pub fn open(path: &Path) -> bool {
    let path = wide(&path.to_string_lossy());
    // SAFETY: both strings are zero-terminated and outlive the call.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(path.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    // Documented: values above 32 mean success.
    result.0 as usize > 32
}

/// Shows a file selected in the file explorer.
pub fn reveal(path: &Path) -> bool {
    let path = wide(&path.to_string_lossy());
    // SAFETY: the item list is freed after use, as documented.
    unsafe {
        let item = ILCreateFromPathW(PCWSTR(path.as_ptr()));
        if item.is_null() {
            return false;
        }
        let shown = SHOpenFolderAndSelectItems(item, None, 0).is_ok();
        ILFree(Some(item));
        shown
    }
}

/// Tells whether the user turned the animations of Windows off.
pub fn prefers_stillness() -> bool {
    let mut is_animated = BOOL::from(true);
    let answer = Some((&raw mut is_animated).cast());
    let flags = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default();
    // SAFETY: this question is answered in a BOOL, which outlives the call.
    let known = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, answer, flags) };
    known.is_ok() && !is_animated.as_bool()
}

/// Tells whether Windows saves the battery.
pub fn saves_energy() -> bool {
    let mut power = SYSTEM_POWER_STATUS::default();
    // SAFETY: the answer is written in this structure, which outlives the call.
    let known = unsafe { GetSystemPowerStatus(&raw mut power) };
    known.is_ok() && power.SystemStatusFlag == 1
}

/// The colours of the contrast theme of Windows, when the user has one.
pub fn contrast() -> Option<Contrast> {
    let mut chosen = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    let size = chosen.cbSize;
    let answer = Some((&raw mut chosen).cast());
    let flags = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default();
    // SAFETY: this question is answered in this structure, which says its size and outlives the call.
    unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, answer, flags) }.ok()?;
    let color = |index| {
        // SAFETY: plain query, which has an answer for each of these names.
        let [red, green, blue, _] = unsafe { GetSysColor(index) }.to_le_bytes();
        u32::from_be_bytes([0xff, red, green, blue])
    };
    let is_chosen = chosen.dwFlags.contains(HCF_HIGHCONTRASTON);
    is_chosen.then(|| Contrast {
        paper: color(COLOR_WINDOW),
        ink: color(COLOR_WINDOWTEXT),
        link: color(COLOR_HOTLIGHT),
        selection: color(COLOR_HIGHLIGHT),
        on_selection: color(COLOR_HIGHLIGHTTEXT),
    })
}

/// Tells whether Windows asks applications for a dark theme.
pub fn prefers_dark() -> bool {
    let mut light = 1u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: the buffer and its size match the requested type.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast()),
            Some(&mut size),
        )
    };
    status.is_ok() && light == 0
}
