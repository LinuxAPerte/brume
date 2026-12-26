//! What is left of the memory of the computer.

use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

/// Part of the memory that programs can still take, from 0 to 1. `None` when Windows does not say.
pub fn free_part() -> Option<f64> {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: the structure has the size written in it.
    unsafe { GlobalMemoryStatusEx(&mut status) }.ok()?;
    // Windows refuses memory once it has promised all that it could write on the disk, even when some is free.
    let part = |free: u64, total: u64| free as f64 / total.max(1) as f64;
    let real = part(status.ullAvailPhys, status.ullTotalPhys);
    Some(real.min(part(status.ullAvailPageFile, status.ullTotalPageFile)))
}
