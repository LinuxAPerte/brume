//! Microsoft WebView2, the engine of Brume on Windows.
//!
//! `unsafe` is allowed here because every WebView2 method is a COM call. All of them happen on the
//! main thread, on objects kept alive by the reference counting of the `windows` crate.
#![allow(unsafe_code)]

/// Reads a text property.
macro_rules! text {
    ($object:expr, $getter:ident) => {{
        let mut value = windows::core::PWSTR::null();
        // SAFETY: the getter fills a string that `take` copies and frees.
        #[allow(unused_unsafe)]
        let read = unsafe { $object.$getter(&mut value) };
        read.map(|()| crate::platform::text::take(value))
    }};
}

/// Reads a yes or no property.
macro_rules! flag {
    ($object:expr, $getter:ident) => {{
        let mut value = windows::core::BOOL::default();
        // SAFETY: the getter writes to a local variable.
        #[allow(unused_unsafe)]
        let read = unsafe { $object.$getter(&mut value) };
        read.map(|()| value.as_bool())
    }};
}

/// Reads a number or an enumeration.
macro_rules! value {
    ($object:expr, $getter:ident) => {{
        let mut value = Default::default();
        // SAFETY: the getter writes to a local variable.
        #[allow(unused_unsafe)]
        let read = unsafe { $object.$getter(&mut value) };
        read.map(|()| value)
    }};
}

mod backgrounds;
mod capture;
pub mod content;
mod cookies;
mod crash_reports;
pub mod dialogs;
pub mod downloads;
pub mod environment;
mod extensions;
mod fill;
mod find;
mod forms;
mod graphics;
pub mod keys;
mod listeners;
mod memory;
pub mod outgoing;
mod overrides;
mod pictures;
mod protocol;
pub mod requests;
mod shares;
pub mod sign_in;
mod spelling;
pub mod view;
mod weight;
