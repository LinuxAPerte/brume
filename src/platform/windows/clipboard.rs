//! What the user copies from the interface, and pastes in it.

use windows::{
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL},
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard,
                RegisterClipboardFormatW, SetClipboardData,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
        },
    },
    core::w,
};

use super::{Result, text::wide};

/// The format of a text. The crate has it with the documents that contain others, which are not used here.
const UNICODE_TEXT: u32 = 13;
/// A picture as Windows always knew it, and the size of what is written before its points.
const BITMAP: u32 = 8;
const BITMAP_HEADER: u32 = 40;

/// Puts a text in the clipboard, in place of what it had.
pub fn copy(text: &str) -> Result<()> {
    let units = wide(text);
    let bytes: Vec<u8> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
    put(&[(UNICODE_TEXT, &bytes)])
}

/// Puts a picture there, for the programs that read files and for those that only know the older format. `colors` has the red,
/// the green, the blue and the opacity of each point.
pub fn copy_picture(png: &[u8], width: u32, height: u32, colors: &[u8]) -> Result<()> {
    // SAFETY: a plain call. The name is copied.
    let file = unsafe { RegisterClipboardFormatW(w!("PNG")) };
    put(&[(file, png), (BITMAP, &bitmap(width, height, colors))])
}

/// The older format: from the last line to the first one, and from blue to red.
fn bitmap(width: u32, height: u32, colors: &[u8]) -> Vec<u8> {
    let mut bitmap = Vec::with_capacity(BITMAP_HEADER as usize + colors.len());
    // One plane of 32 bits, without compression.
    for field in [
        BITMAP_HEADER,
        width,
        height,
        1 | 32 << 16,
        0,
        colors.len() as u32,
        0,
        0,
        0,
        0,
    ] {
        bitmap.extend(field.to_le_bytes());
    }
    let lines = colors.chunks_exact(width as usize * 4).rev();
    let points = lines.flat_map(|line| line.as_chunks::<4>().0);
    bitmap.extend(points.flat_map(|point| [point[2], point[1], point[0], point[3]]));
    bitmap
}

/// Replaces what the clipboard had with the same thing in several formats.
fn put(contents: &[(u32, &[u8])]) -> Result<()> {
    // SAFETY: the clipboard is always closed.
    unsafe {
        OpenClipboard(None)?;
        let given = EmptyClipboard().and_then(|()| {
            contents
                .iter()
                .try_for_each(|(format, content)| give(*format, content))
        });
        let _ = CloseClipboard();
        given
    }
}

fn give(format: u32, content: &[u8]) -> Result<()> {
    // SAFETY: the block has the size of the content, which is written before it is given. Windows owns it from then on; until
    // then, it is freed here.
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, content.len())?;
        let place = GlobalLock(block).cast::<u8>();
        let given = if place.is_null() {
            Err(windows::core::Error::from_thread())
        } else {
            place.copy_from_nonoverlapping(content.as_ptr(), content.len());
            // It says that nothing locks it any more, as an error.
            let _ = GlobalUnlock(block);
            SetClipboardData(format, Some(HANDLE(block.0))).map(drop)
        };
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_older_format_starts_from_the_last_line() {
        let [red, green, blue, white] = [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [255; 4],
        ];
        let bitmap = bitmap(1, 4, &[red, green, blue, white].concat());
        let (header, points) = bitmap.split_at(BITMAP_HEADER as usize);
        assert_eq!(
            header[..16],
            [40, 0, 0, 0, 1, 0, 0, 0, 4, 0, 0, 0, 1, 0, 32, 0]
        );
        assert_eq!(
            points,
            [
                [255; 4],
                [255, 0, 0, 255],
                [0, 255, 0, 255],
                [0, 0, 255, 255]
            ]
            .concat()
        );
    }
}
