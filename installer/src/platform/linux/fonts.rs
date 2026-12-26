//! The fonts of Brume, for this program only.

use std::{
    ffi::{CString, c_char, c_int, c_uchar, c_void},
    fs::{self, File},
    io::{self, Write},
    os::fd::AsRawFd,
    process,
};

#[link(name = "fontconfig")]
unsafe extern "C" {
    /// The configuration of the program when `config` is null.
    fn FcConfigAppFontAddFile(config: *mut c_void, file: *const c_uchar) -> c_int;
}

/// To be called before the first text. Without them, the system uses another font.
pub fn load() {
    for (number, font) in [
        include_bytes!("../../../fonts/departure-mono.otf").as_slice(),
        include_bytes!("../../../fonts/atkinson-hyperlegible-mono.ttf"),
    ]
    .into_iter()
    .enumerate()
    {
        let _ = load_one(number, font);
    }
}

/// The library of the fonts only reads files. This one has no name any more: it goes with the program.
fn load_one(number: usize, font: &[u8]) -> io::Result<()> {
    let path = std::env::temp_dir().join(format!("brume-setup-{}-{number}", process::id()));
    let mut file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)?;
    fs::remove_file(&path)?;
    file.write_all(font)?;
    let name = CString::new(format!("/proc/self/fd/{}", file.as_raw_fd()))?;
    let name: *const c_char = name.as_ptr();
    // SAFETY: the name ends with a zero and is copied. This happens before any other use of the library, on the
    // only thread.
    unsafe { FcConfigAppFontAddFile(std::ptr::null_mut(), name.cast()) };
    // The font is read again for each size.
    std::mem::forget(file);
    Ok(())
}
