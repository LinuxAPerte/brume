//! The font of a field: the one of Brume, or the one of Windows for the simple style.

use std::{path::PathBuf, sync::OnceLock};

use brume_native::{FONT_OF_FIELDS, Field};
use windows::{
    Win32::Graphics::Gdi::{
        AddFontMemResourceEx, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET, FF_MODERN,
        FF_SWISS, FIXED_PITCH, HFONT, OUT_DEFAULT_PRECIS, PROOF_QUALITY, VARIABLE_PITCH,
    },
    core::w,
};

/// The font is only known to this program, and not written anywhere.
pub fn give() {
    static IS_GIVEN: OnceLock<bool> = OnceLock::new();
    IS_GIVEN.get_or_init(|| {
        let mut count = 0;
        // SAFETY: the font is a static table of this length. Windows has its own copy after the call.
        let font = unsafe {
            AddFontMemResourceEx(
                FONT_OF_FIELDS.as_ptr().cast(),
                FONT_OF_FIELDS.len() as u32,
                None,
                &raw mut count,
            )
        };
        !font.is_invalid()
    });
}

/// Windows 10 only has the font that came before.
fn has_variable_font() -> bool {
    static HAS: OnceLock<bool> = OnceLock::new();
    *HAS.get_or_init(|| {
        let folder = std::env::var_os("SystemRoot").map(PathBuf::from);
        folder.is_some_and(|folder| folder.join("Fonts\\SegUIVar.ttf").is_file())
    })
}

/// Height of the control: its line is a little higher than the letters, and higher with those of the system.
pub fn line(field: &Field) -> i32 {
    let parts = if field.is_of_system { 1.35 } else { 1.3 };
    (field.size * parts).ceil() as i32
}

/// The caller deletes it.
pub fn of(field: &Field) -> HFONT {
    let (family, kind) = if !field.is_of_system {
        // Without ours, Windows takes another one whose letters have the same width too.
        (w!("Brume Mono"), FIXED_PITCH.0 | FF_MODERN.0)
    } else if has_variable_font() {
        (w!("Segoe UI Variable Text"), VARIABLE_PITCH.0 | FF_SWISS.0)
    } else {
        (w!("Segoe UI"), VARIABLE_PITCH.0 | FF_SWISS.0)
    };
    // SAFETY: a plain call. The name is a static string.
    unsafe {
        CreateFontW(
            -(field.size.round() as i32),
            0,
            0,
            0,
            // The font of Brume has one weight. Windows would draw another one by smearing it.
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            PROOF_QUALITY,
            u32::from(kind),
            family,
        )
    }
}
