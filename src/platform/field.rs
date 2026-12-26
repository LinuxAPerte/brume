//! A line where the user writes. It belongs to the system, which knows the input methods, the selection, the
//! clipboard and the screen readers. It is only there while the user writes.

use brume_native::FieldKey;

pub use super::system::field::TextField;

pub trait Writer {
    fn wrote(&self, text: &str);
    /// Returns false when the field keeps the key.
    fn key(&self, key: FieldKey, text: &str) -> bool;
    /// Something else in the window took the keyboard.
    fn left(&self);
}
