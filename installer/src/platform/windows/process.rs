//! Settings of this process and of the ones it starts.

use std::{fs::File, io, os::windows::io::AsRawHandle};

use windows::Win32::{
    Foundation::{HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation},
    System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories},
};

/// Loads the libraries of Windows only, never one that stands next to the program.
pub fn prepare() {
    // SAFETY: plain call. The libraries known at the start follow the same rule, set in `build.rs`.
    let _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
}

/// The processes started from now on receive this open file too.
pub fn give_to_children(file: &File) -> io::Result<()> {
    // SAFETY: the handle is open as long as `file` is borrowed.
    unsafe {
        SetHandleInformation(
            HANDLE(file.as_raw_handle()),
            HANDLE_FLAG_INHERIT.0,
            HANDLE_FLAG_INHERIT,
        )
    }
    .map_err(io::Error::from)
}
