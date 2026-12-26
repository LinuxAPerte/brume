//! Files moved from one folder to another.

use std::{io, path::Path};

use windows::{
    Win32::Storage::FileSystem::{
        MOVE_FILE_FLAGS, MOVEFILE_COPY_ALLOWED, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        MoveFileExW,
    },
    core::PCWSTR,
};

use super::text::wide;

/// Moves a file, even to another disk, with the marks that Windows keeps next to its content. Fails when
/// `to` exists, unless it `replaces` it.
pub fn move_file(from: &Path, to: &Path, replaces: bool) -> io::Result<()> {
    let from = wide(&from.to_string_lossy());
    let to = wide(&to.to_string_lossy());
    let replacing = if replaces {
        MOVEFILE_REPLACE_EXISTING
    } else {
        MOVE_FILE_FLAGS(0)
    };
    // SAFETY: both paths are zero-terminated and outlive the call.
    unsafe {
        MoveFileExW(
            PCWSTR(from.as_ptr()),
            PCWSTR(to.as_ptr()),
            MOVEFILE_COPY_ALLOWED | MOVEFILE_WRITE_THROUGH | replacing,
        )
    }?;
    Ok(())
}
