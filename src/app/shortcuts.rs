//! Keyboard shortcuts. They work from the pages and from the interface.

use crate::engine::{Key, KeyPress};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    NewTab,
    CloseTab,
    ReopenTab,
    NextTab,
    PreviousTab,
    /// Position in the list, the last one being 8.
    SelectTab(u8),
    FocusAddress,
    Palette,
    Reload,
    Stop,
    Back,
    Forward,
    Find,
    FindNext,
    FindPrevious,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Fullscreen,
    Veil,
    Quit,
    Read,
    Bookmark,
    Bubble,
    Group,
    CutWire,
    Downloads,
    Settings,
    Print,
    Capture,
    DevTools,
}

impl Action {
    /// What is typed next is for Brume, and not for the page.
    pub fn leads_to_a_field(self) -> bool {
        matches!(
            self,
            Self::FocusAddress | Self::Palette | Self::Find | Self::NewTab
        )
    }
}

/// Returns the action of a key, if it has one.
pub fn action(press: KeyPress) -> Option<Action> {
    let KeyPress {
        key,
        control,
        shift,
        alt,
    } = press;
    // AltGr is seen as Ctrl+Alt: it types characters on many keyboards.
    if control && alt {
        return None;
    }
    Some(match (control, shift, alt, key) {
        (true, false, _, Key::Letter('T')) => Action::NewTab,
        (true, true, _, Key::Letter('T')) => Action::ReopenTab,
        (true, false, _, Key::Letter('W') | Key::Function(4)) => Action::CloseTab,
        (true, false, _, Key::Tab | Key::PageDown) => Action::NextTab,
        (true, true, _, Key::Tab) | (true, false, _, Key::PageUp) => Action::PreviousTab,
        (true, false, _, Key::Digit(digit @ 1..=9)) => Action::SelectTab(digit - 1),
        (true, false, _, Key::Letter('L'))
        | (false, false, true, Key::Letter('D'))
        | (false, false, false, Key::Function(6)) => Action::FocusAddress,
        (true, false, _, Key::Letter('K')) => Action::Palette,
        (true, _, _, Key::Letter('R')) | (_, false, false, Key::Function(5)) => Action::Reload,
        (false, false, true, Key::Left) => Action::Back,
        (false, false, true, Key::Right) => Action::Forward,
        (true, false, _, Key::Letter('F')) => Action::Find,
        (true, false, _, Key::Letter('G')) | (false, false, false, Key::Function(3)) => {
            Action::FindNext
        }
        (true, true, _, Key::Letter('G')) | (false, true, false, Key::Function(3)) => {
            Action::FindPrevious
        }
        (true, _, _, Key::Plus) => Action::ZoomIn,
        (true, _, _, Key::Minus) => Action::ZoomOut,
        (true, false, _, Key::Digit(0)) => Action::ZoomReset,
        (false, false, false, Key::Function(11)) => Action::Fullscreen,
        (false, false, false, Key::Function(8)) => Action::Read,
        (false, false, false, Key::Function(9)) => Action::Veil,
        (false, false, true, Key::Function(4)) => Action::Quit,
        (true, false, _, Key::Letter('D')) => Action::Bookmark,
        // There is no bubble elsewhere.
        (true, true, _, Key::Letter('B')) if cfg!(target_os = "linux") => Action::Bubble,
        (false, true, true, Key::Letter('G')) => Action::Group,
        (true, false, _, Key::Letter('J')) => Action::Downloads,
        (true, false, _, Key::Comma) => Action::Settings,
        (true, false, _, Key::Letter('P')) => Action::Print,
        (true, true, _, Key::Letter('S')) => Action::Capture,
        (false, false, false, Key::Function(12)) | (true, true, _, Key::Letter('I')) => {
            Action::DevTools
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: Key, control: bool, shift: bool, alt: bool) -> Option<Action> {
        action(KeyPress {
            key,
            control,
            shift,
            alt,
        })
    }

    #[test]
    fn main_shortcuts() {
        assert_eq!(
            press(Key::Letter('T'), true, false, false),
            Some(Action::NewTab)
        );
        assert_eq!(
            press(Key::Letter('T'), true, true, false),
            Some(Action::ReopenTab)
        );
        assert_eq!(
            press(Key::Letter('W'), true, false, false),
            Some(Action::CloseTab)
        );
        assert_eq!(
            press(Key::Letter('L'), true, false, false),
            Some(Action::FocusAddress)
        );
        assert_eq!(
            press(Key::Letter('K'), true, false, false),
            Some(Action::Palette)
        );
        assert_eq!(
            press(Key::Letter('R'), true, false, false),
            Some(Action::Reload)
        );
        assert_eq!(press(Key::Tab, true, false, false), Some(Action::NextTab));
        assert_eq!(
            press(Key::Tab, true, true, false),
            Some(Action::PreviousTab)
        );
        assert_eq!(
            press(Key::Digit(9), true, false, false),
            Some(Action::SelectTab(8))
        );
        assert_eq!(
            press(Key::Letter('B'), true, true, false),
            cfg!(target_os = "linux").then_some(Action::Bubble)
        );
    }

    #[test]
    fn plain_keys_belong_to_the_page() {
        assert_eq!(press(Key::Letter('T'), false, false, false), None);
        assert_eq!(press(Key::Letter('C'), true, false, false), None);
        assert_eq!(press(Key::Escape, false, false, false), None);
        assert_eq!(press(Key::Letter('E'), true, false, true), None);
        assert_eq!(press(Key::Letter('G'), true, true, true), None);
    }
}
