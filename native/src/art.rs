//! The icons, turned into bits when Brume is built.

/// Rows of cells. The lowest bit is the cell on the left.
#[derive(Debug, PartialEq)]
pub struct Icon {
    /// Cells on each side.
    pub size: i32,
    pub full: [u16; 12],
    /// Drawn with less strength.
    pub soft: [u16; 12],
    /// The same one in the simple style.
    pub symbol: &'static Symbol,
}

/// The path of an SVG file. `crate::symbols` draws it.
#[derive(Debug, PartialEq)]
pub struct Symbol {
    /// Length of each side of the file.
    pub side: f64,
    /// Width of the line that follows the path. Without one, the path is filled.
    pub line: f64,
    pub path: &'static str,
}

#[expect(dead_code, reason = "not all the icons have a place yet")]
#[rustfmt::skip]
pub mod icons {
    use super::{Icon, Symbol};

    include!(concat!(env!("OUT_DIR"), "/icons.rs"));
}
