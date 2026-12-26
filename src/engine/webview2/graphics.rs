//! The process of the engine that draws. It keeps what it used for the pages that are gone: after ten pages,
//! it holds twice the memory of a new one. The engine starts another as soon as it ends, and the pages only
//! miss a few images.

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::core::{Interface, Result};

use super::environment::Environment;
use crate::platform::process;

impl Environment {
    /// Memory of this process, in bytes. `None` when there is none.
    pub fn graphics_memory(&self) -> Option<u64> {
        process::private_memory(self.graphics_process().ok()??)
    }

    /// Replaces this process by a new one, with the same options.
    pub fn renew_graphics(&self) {
        if let Ok(Some(process)) = self.graphics_process() {
            // After an end that looks like a failure, the engine would draw without the graphics card.
            process::end(process);
        }
    }

    fn graphics_process(&self) -> Result<Option<u32>> {
        // SAFETY: plain calls on live objects.
        unsafe {
            let processes = self
                .0
                .cast::<ICoreWebView2Environment8>()?
                .GetProcessInfos()?;
            for index in 0..value!(processes, Count)? {
                let process = processes.GetValueAtIndex(index)?;
                if value!(process, Kind)? == COREWEBVIEW2_PROCESS_KIND_GPU {
                    return Ok(Some(value!(process, ProcessId)? as u32));
                }
            }
        }
        Ok(None)
    }
}
