//! The interface of Brume, drawn by Brume itself: no web engine, no graphics card, no library of controls.
//!
//! It receives the same state as the web interface, part by part, and answers with the same commands. The
//! system gives it the mouse and the keyboard, asks what changed, and copies the pixels to the window.

#![forbid(unsafe_code)]

mod art;
mod asking;
mod bars;
mod bookmark;
mod brush;
mod canvas;
mod column;
mod dates;
mod downloads;
mod file;
mod find;
mod fonts;
mod gallery;
mod geometry;
mod group_list;
mod guard;
mod interface;
mod list;
mod menu;
mod mouse;
mod mullvad;
#[cfg(test)]
mod node;
mod notices;
mod page_menu;
mod palette;
mod paste;
mod pen;
mod pictures;
mod question;
mod rest;
#[cfg(test)]
mod same_files;
#[cfg(test)]
mod same_menus;
#[cfg(test)]
mod same_mullvad;
#[cfg(test)]
mod same_palette;
#[cfg(test)]
mod same_panels;
#[cfg(test)]
mod same_site;
#[cfg(test)]
mod same_vault;
mod scene;
mod scrolls;
mod shades;
mod site;
mod smooth;
mod state;
mod suggest;
mod symbols;
mod tab_menu;
mod texts;
mod theme;
mod typing;
mod vault;

pub use bookmark::Entry;
pub use canvas::Canvas;
pub use column::Column;
pub use fonts::{FONT, FONT_OF_FIELDS, Letters};
pub use geometry::Rect;
pub use group_list::InList;
pub use interface::Interface;
pub use menu::MenuKey;
pub use mullvad::Step;
pub use paste::{one_line, straight};
pub use question::draws_question;
pub use scene::{Id, Part, Role};
pub use site::Choice;
pub use theme::{Contrast, Theme};
pub use typing::{Field, FieldKey};
