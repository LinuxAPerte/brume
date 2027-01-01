//! What goes wrong around Brume: the engine or the interface stops, or a file keeps whoever opens it waiting, as a slow
//! disk or another program can do.
#![allow(unsafe_code)]

use std::{
    fs::{self, File},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
    thread,
    time::Duration,
};

use serde_json::json;
use windows::Win32::{
    Foundation::{ERROR_IO_PENDING, HANDLE, LPARAM, WPARAM},
    Storage::FileSystem::FILE_FLAG_OVERLAPPED,
    System::{
        IO::{DeviceIoControl, OVERLAPPED},
        Ioctl::FSCTL_REQUEST_BATCH_OPLOCK,
    },
    UI::WindowsAndMessaging::{
        FindWindowExW, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PBT_APMSUSPEND, PostMessageW,
        WM_POWERBROADCAST,
    },
};

use super::{Browser, wait_until};

impl Browser<'_> {
    /// Tells Brume and its engine what Windows says when the computer goes to sleep, then when it wakes up. The engine closes
    /// its connections, and the one of the test with them.
    pub fn sleep_and_wake(&mut self) {
        self.desktop.run(|| {
            for step in [PBT_APMSUSPEND, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND] {
                let mut last = None;
                // SAFETY: plain calls; a window that disappears meanwhile only gives an error.
                unsafe {
                    while let Ok(window) = FindWindowExW(None, last, None, None) {
                        let step = WPARAM(step as usize);
                        let _ = PostMessageW(Some(window), WM_POWERBROADCAST, step, LPARAM(0));
                        last = Some(window);
                    }
                }
                thread::sleep(Duration::from_secs(1));
            }
        });
        self.wait_for_new_engine();
    }

    /// Stops the engine with all its pages, as a defect would do.
    pub fn crash_engine(&self) {
        // There is nobody left to answer.
        let _ = self.devtools.call(None, "Browser.crash", json!({}));
    }

    /// Stops the interface alone, as a defect would do, and waits for the next one.
    #[track_caller]
    pub fn crash_interface(&self) {
        let interfaces = || {
            let targets = self.devtools.targets().into_iter();
            targets
                .filter(|(url, _)| url.contains("brume.invalid"))
                .map(|(_, id)| id)
                .collect::<Vec<_>>()
        };
        let former = interfaces();
        self.interface().crash();
        wait_until("another interface opens", || {
            let found = interfaces();
            !found.is_empty() && found.iter().all(|id| !former.contains(id))
        });
        self.wait_for_the_interface();
    }
}

/// Whoever opens this file waits, until it is dropped.
pub struct Stuck {
    _file: File,
    /// Windows writes there as long as the file is open.
    _answer: Box<OVERLAPPED>,
}

impl Stuck {
    pub fn new(path: &Path) -> Self {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
        let file = File::options()
            .read(true)
            .custom_flags(FILE_FLAG_OVERLAPPED.0)
            .open(path)
            .unwrap();
        let mut answer = Box::<OVERLAPPED>::default();
        // SAFETY: the answer stays at the same place for as long as the file is open.
        let asked = unsafe {
            DeviceIoControl(
                HANDLE(file.as_raw_handle()),
                FSCTL_REQUEST_BATCH_OPLOCK,
                None,
                0,
                None,
                0,
                None,
                Some(&raw mut *answer),
            )
        };
        assert_eq!(asked.unwrap_err().code(), ERROR_IO_PENDING.to_hresult());
        Self {
            _file: file,
            _answer: answer,
        }
    }
}
