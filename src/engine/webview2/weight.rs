//! Which page uses the memory. A page can need several processes, and a process can hold several pages.

use std::collections::{HashMap, HashSet};

use webview2_com::{GetProcessExtendedInfosCompletedHandler, Microsoft::Web::WebView2::Win32::*};
use windows::core::{Interface, Result};

use super::{environment::Environment, view::View};
use crate::platform::process;

impl Environment {
    /// Gives the memory of each page, in bytes, by the number of its main frame. Every process works to answer.
    pub fn weigh_pages(&self, done: impl FnOnce(HashMap<u32, u64>) + 'static) {
        let handler =
            GetProcessExtendedInfosCompletedHandler::create(Box::new(move |status, processes| {
                let weights = status.and_then(|()| processes.map(|all| weigh(&all)).transpose());
                done(weights.ok().flatten().unwrap_or_default());
                Ok(())
            }));
        // SAFETY: plain call on a live object. Without an answer, nothing is known of the weights.
        let _ = unsafe {
            self.0
                .cast::<ICoreWebView2Environment13>()
                .and_then(|environment| environment.GetProcessExtendedInfos(&handler))
        };
    }
}

impl View {
    /// Number of the main frame, the same as the one of `weigh_pages`.
    pub fn frame_number(&self) -> Option<u32> {
        let view = self.raw().cast::<ICoreWebView2_20>().ok()?;
        value!(view, FrameId).ok()
    }
}

fn weigh(processes: &ICoreWebView2ProcessExtendedInfoCollection) -> Result<HashMap<u32, u64>> {
    let mut weights = HashMap::new();
    for index in 0..value!(processes, Count)? {
        // SAFETY: plain calls on live objects.
        let (process, frames) = unsafe {
            let one = processes.GetValueAtIndex(index)?;
            (one.ProcessInfo()?, one.AssociatedFrameInfos()?)
        };
        let pages = pages_of(&frames)?;
        let memory = process::private_memory(value!(process, ProcessId)? as u32).unwrap_or(0);
        let share = memory / pages.len().max(1) as u64;
        for page in pages {
            *weights.entry(page).or_default() += share;
        }
    }
    Ok(weights)
}

/// Numbers of the main frames of these ones.
fn pages_of(frames: &ICoreWebView2FrameInfoCollection) -> Result<HashSet<u32>> {
    let mut pages = HashSet::new();
    // SAFETY: plain calls on live objects.
    unsafe {
        let all = frames.GetIterator()?;
        while flag!(all, HasCurrent)? {
            let mut frame = all.GetCurrent()?.cast::<ICoreWebView2FrameInfo2>()?;
            // The main frame has no parent.
            while let Ok(parent) = frame.ParentFrameInfo() {
                frame = parent.cast()?;
            }
            pages.insert(value!(frame, FrameId)?);
            flag!(all, MoveNext)?;
        }
    }
    Ok(pages)
}
