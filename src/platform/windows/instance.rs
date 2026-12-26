//! Only one browser may use a data folder: cleaning it while another one runs would destroy data.
//! A second start hands its address over to the first one.

use std::{
    cell::RefCell,
    collections::hash_map::DefaultHasher,
    ffi::c_void,
    hash::{Hash, Hasher},
    path::Path,
    thread,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_ABANDONED, WAIT_OBJECT_0, WPARAM},
        System::{
            DataExchange::COPYDATASTRUCT,
            Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
        },
        UI::WindowsAndMessaging::{
            AllowSetForegroundWindow, FindWindowExW, GetPropW, GetWindowThreadProcessId,
            RemovePropW, SMTO_ABORTIFHUNG, SendMessageTimeoutW, SetPropW, WM_COPYDATA,
        },
    },
    core::{PCWSTR, Result},
};

use super::{text::wide, window::CLASS_NAME};
use crate::platform::window::Window;

/// Longest time left to a closing browser to erase its data.
const CLOSING_TIMEOUT: Duration = Duration::from_secs(20);
/// Longest address accepted from another start, in UTF-16 units.
const MAX_ADDRESS: usize = 32 * 1024;

thread_local! {
    static INCOMING: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Held as long as the data folder is in use.
pub struct Instance {
    mutex: HANDLE,
    name: Vec<u16>,
}

pub enum Start {
    First(Instance),
    /// The running browser received the address.
    HandedOver,
    /// Another browser holds the data folder and does not answer.
    Busy,
}

pub fn start(data_dir: &Path, address: &str) -> Result<Start> {
    let name = wide(&name_of(data_dir));
    // SAFETY: `name` is a zero-terminated string that outlives the call.
    let mutex = unsafe { CreateMutexW(None, false, PCWSTR(name.as_ptr()))? };
    let deadline = Instant::now() + CLOSING_TIMEOUT;
    loop {
        // SAFETY: `mutex` is the valid handle created above.
        let state = unsafe { WaitForSingleObject(mutex, 0) };
        if state == WAIT_OBJECT_0 || state == WAIT_ABANDONED {
            return Ok(Start::First(Instance { mutex, name }));
        }
        let handed_over = find(&name).is_some_and(|window| send(window, address));
        if handed_over || Instant::now() > deadline {
            // SAFETY: `mutex` is not used after this.
            let _ = unsafe { CloseHandle(mutex) };
            return Ok(if handed_over {
                Start::HandedOver
            } else {
                Start::Busy
            });
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// The same name for every way of writing the path of the folder, which must exist.
fn name_of(data_dir: &Path) -> String {
    // Only used here: the engine does not support every path in this form. Some drivers of virtual
    // disks cannot give it, and only an identical spelling is recognised then.
    let path = data_dir
        .canonicalize()
        .unwrap_or_else(|_| data_dir.to_owned());
    let mut hasher = DefaultHasher::new();
    path.to_string_lossy().to_lowercase().hash(&mut hasher);
    format!("Local\\Brume-{:016x}", hasher.finish())
}

impl Instance {
    /// From now on, other starts are sent to this window.
    pub fn accept(&self, window: &Window) {
        // SAFETY: the property is a plain mark, removed by `refuse`.
        let _ = unsafe {
            SetPropW(
                window.hwnd(),
                PCWSTR(self.name.as_ptr()),
                Some(HANDLE(1 as _)),
            )
        };
    }

    /// From now on, other starts wait for the end of this process.
    pub fn refuse(&self, window: &Window) {
        // SAFETY: plain call with a zero-terminated name.
        let _ = unsafe { RemovePropW(window.hwnd(), PCWSTR(self.name.as_ptr())) };
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: the mutex was acquired by `start` on this thread.
        unsafe {
            let _ = ReleaseMutex(self.mutex);
            let _ = CloseHandle(self.mutex);
        }
    }
}

fn find(name: &[u16]) -> Option<HWND> {
    let mut window = None;
    loop {
        // SAFETY: plain queries; a window that disappears meanwhile only gives an error.
        unsafe {
            let next = FindWindowExW(None, window, CLASS_NAME, None).ok()?;
            if !GetPropW(next, PCWSTR(name.as_ptr())).is_invalid() {
                return Some(next);
            }
            window = Some(next);
        }
    }
}

fn send(window: HWND, address: &str) -> bool {
    let address: Vec<u16> = address.encode_utf16().take(MAX_ADDRESS).collect();
    let data = COPYDATASTRUCT {
        dwData: 0,
        cbData: (address.len() * 2) as u32,
        lpData: address.as_ptr() as *mut c_void,
    };
    // SAFETY: `data` and `address` outlive the call, which is synchronous.
    unsafe {
        let mut process = 0;
        GetWindowThreadProcessId(window, Some(&mut process));
        let _ = AllowSetForegroundWindow(process);
        SendMessageTimeoutW(
            window,
            WM_COPYDATA,
            WPARAM(0),
            LPARAM(&raw const data as isize),
            SMTO_ABORTIFHUNG,
            3000,
            None,
        )
        .0 != 0
    }
}

/// Reads the address sent by another start.
///
/// # Safety
/// `data` must be the parameter of the `WM_COPYDATA` message being handled.
pub unsafe fn receive(data: LPARAM) {
    // SAFETY: guaranteed by the caller; the buffer length is given by the system, and the text is
    // copied before returning. Any process of the session can send this message, so the size is
    // limited and the text is treated like something typed in the address bar.
    let text = unsafe {
        let data = &*(data.0 as *const COPYDATASTRUCT);
        if data.lpData.is_null() {
            String::new()
        } else {
            let length = (data.cbData as usize / 2).min(MAX_ADDRESS);
            String::from_utf16_lossy(std::slice::from_raw_parts(data.lpData.cast(), length))
        }
    };
    INCOMING.with_borrow_mut(|incoming| incoming.push(text));
}

pub fn take_incoming() -> Vec<String> {
    INCOMING.take()
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use windows::Win32::Storage::FileSystem::GetShortPathNameW;

    use super::*;

    /// Windows can be told to give no short name: this then returns the same path.
    fn short(path: &str) -> String {
        let mut buffer = [0; 512];
        // SAFETY: the path is zero-terminated and the length of the buffer goes with it.
        let length =
            unsafe { GetShortPathNameW(PCWSTR(wide(path).as_ptr()), Some(&mut buffer)) as usize };
        String::from_utf16_lossy(&buffer[..length])
    }

    #[test]
    fn every_spelling_of_a_folder_is_the_same_instance() {
        let name = format!("Brume instance {}", std::process::id());
        let folder = env::temp_dir().join(&name);
        let other = folder.join("other");
        fs::create_dir_all(&other).unwrap();
        let path = folder.to_str().unwrap();
        for spelling in [
            format!("{path}\\"),
            path.replace('\\', "/"),
            path.to_uppercase(),
            format!("{path}\\other\\..\\.\\"),
            short(path),
        ] {
            assert_eq!(
                name_of(Path::new(&spelling)),
                name_of(&folder),
                "{spelling}"
            );
        }
        assert_ne!(name_of(&other), name_of(&folder));
        fs::remove_dir_all(&folder).unwrap();
    }
}
