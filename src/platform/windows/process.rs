//! Settings of this process, and the end of the engine when it does not stop by itself.

use windows::Win32::{
    Foundation::CloseHandle,
    System::{
        Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
        LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories},
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
        Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
            TerminateProcess, WaitForSingleObject,
        },
    },
    UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
};

/// Prepares the process. Must be called first, before any other thread exists.
pub fn prepare() {
    // SAFETY: plain call. From now on, only the libraries of Windows are found by their name. The ones
    // known at the start follow the same rule, set in `build.rs`.
    let _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
    // The engine reads its options from these variables too, which could remove the proxy or bring
    // back what was turned off.
    let engine_variables: Vec<_> = std::env::vars_os()
        .map(|(name, _)| name)
        .filter(|name| is_engine_variable(name))
        .collect();
    for name in engine_variables {
        // SAFETY: no other thread is running yet.
        unsafe { std::env::remove_var(name) };
    }
    // SAFETY: COM is started once, on the thread that will run the windows. The scaling setting is
    // also in the manifest: a second attempt only fails.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

fn is_engine_variable(name: &std::ffi::OsStr) -> bool {
    name.to_string_lossy()
        .to_ascii_uppercase()
        .starts_with("WEBVIEW2_")
}

/// Ends a process as if it had finished its work.
pub fn end(id: u32) {
    // SAFETY: the handle is checked, used and closed here.
    unsafe {
        if let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, id) {
            let _ = TerminateProcess(process, 0);
            let _ = CloseHandle(process);
        }
    }
}

/// Memory that only this process uses, in bytes.
pub fn private_memory(id: u32) -> Option<u64> {
    let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = size_of_val(&counters) as u32;
    // SAFETY: the buffer has the size given with it, and the handle is closed once.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        let answer = GetProcessMemoryInfo(process, (&raw mut counters).cast(), size);
        let _ = CloseHandle(process);
        answer.ok()?;
    }
    Some(counters.PrivateUsage as u64)
}

/// Ends a process and waits a moment for its files to be released.
pub fn terminate(id: u32) {
    // SAFETY: the handle is checked, used and closed here.
    unsafe {
        if let Ok(process) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, id) {
            let _ = TerminateProcess(process, 1);
            WaitForSingleObject(process, 3000);
            let _ = CloseHandle(process);
        }
    }
}
