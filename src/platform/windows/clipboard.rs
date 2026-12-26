//! What the user copies from the interface, and pastes in it.

use windows::Win32::{
    Foundation::{GlobalFree, HANDLE, HGLOBAL},
    System::{
        DataExchange::{
            CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
        },
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
    },
};

use super::{Result, text::wide};

/// The format of a text. The crate has it with the documents that contain others, which are not used here.
const UNICODE_TEXT: u32 = 13;

/// Puts a text in the clipboard, in place of what it had.
pub fn copy(text: &str) -> Result<()> {
    let units = wide(text);
    // SAFETY: the block has the size of the text and its zero, which is written before it is given. Windows owns it
    // from then on; until then, it is freed here. The clipboard is always closed.
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, size_of_val(&units[..]))?;
        let place = GlobalLock(block).cast::<u16>();
        if place.is_null() {
            let error = windows::core::Error::from_thread();
            let _ = GlobalFree(Some(block));
            return Err(error);
        }
        place.copy_from_nonoverlapping(units.as_ptr(), units.len());
        // It says that nothing locks it any more, as an error.
        let _ = GlobalUnlock(block);
        let given = OpenClipboard(None).and_then(|()| {
            let given = EmptyClipboard()
                .and_then(|()| SetClipboardData(UNICODE_TEXT, Some(HANDLE(block.0))));
            let _ = CloseClipboard();
            given.map(drop)
        });
        if given.is_err() {
            let _ = GlobalFree(Some(block));
        }
        given
    }
}

/// The text of the clipboard, if it has one.
pub fn text() -> Option<String> {
    // SAFETY: the block belongs to the clipboard, which stays open while it is read, and is read no further than its
    // size. The clipboard is always closed.
    unsafe {
        OpenClipboard(None).ok()?;
        let text = GetClipboardData(UNICODE_TEXT).ok().and_then(|data| {
            let block = HGLOBAL(data.0);
            let place = GlobalLock(block).cast::<u16>();
            if place.is_null() {
                return None;
            }
            let units = std::slice::from_raw_parts(place, GlobalSize(block) / size_of::<u16>());
            let end = units.iter().position(|unit| *unit == 0);
            let text = String::from_utf16_lossy(&units[..end.unwrap_or(units.len())]);
            // It says that nothing locks it any more, as an error.
            let _ = GlobalUnlock(block);
            Some(text)
        });
        let _ = CloseClipboard();
        text
    }
}
