//! One web view: a page, the interface, or the control page of the blocker.

use serde::Serialize;

#[cfg(windows)]
use super::content::Answers;
use super::content::Source;

pub use super::backend::view::View;

/// What a page looks like, in a PNG file.
pub struct Capture {
    pub png: Vec<u8>,
    /// The page is longer.
    pub is_cut: bool,
}

/// A picture as its site gave it: only the hidden page of the blocker opens it.
#[derive(Debug, Serialize)]
pub struct Picture {
    pub kind: String,
    /// In base64.
    pub content: String,
}

/// What a view is allowed to do.
pub enum Role {
    /// The interface: serves its own files and talks to the browser.
    Interface(Source),
    /// A web page, without any link to the browser.
    Page {
        #[cfg_attr(
            target_os = "linux",
            expect(dead_code, reason = "a whole environment is proxied or not")
        )]
        is_proxied: bool,
        /// Answers every request of the page, which then never uses the network.
        #[cfg(windows)]
        answers: Option<Answers>,
    },
    /// The hidden page of the internal extension.
    Blocker,
    /// The small window of an extension that the user added.
    Extension,
}

#[cfg(windows)]
impl Role {
    /// Profiles do not share anything. Only the one of the pages is ever kept on disk.
    pub(super) fn profile(&self) -> &'static str {
        match self {
            Self::Interface(_) => "interface",
            Self::Page { .. } | Self::Blocker | Self::Extension => PAGE_PROFILE,
        }
    }
}

pub const PAGE_PROFILE: &str = "web";

/// A page that the user can go back or forward to.
#[derive(Debug, Clone, PartialEq)]
pub struct Visit {
    pub address: String,
    pub title: String,
}

/// Pages that the user opened in a view, in order.
pub struct Visits {
    pub pages: Vec<Visit>,
    pub current: usize,
}

/// Function that receives the place where the user was in the page.
pub(super) const SCROLL_SCRIPT: &str = include_str!("scroll.js");

/// Function that receives an address, and what its site had kept for the tab.
pub(super) const STORAGE_SCRIPT: &str = include_str!("storage.js");

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// Only Windows cuts them.
    pub corners: Corners,
}

/// With the size of what is missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Corners {
    #[default]
    Whole,
    Round(i32),
    /// A square is missing.
    Notched(i32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColorScheme {
    System,
    Light,
    Dark,
}
