//! Lengths of the style, and pixels of the screen.

/// Pixels of the window, from its top left corner.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub const fn is_empty(self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        (self.left..self.right).contains(&x) && (self.top..self.bottom).contains(&y)
    }

    /// What both have in common. It can be empty.
    pub fn common(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    /// The smallest one that holds both.
    pub fn around(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
}

/// A box in the unit of the style: a pixel at 100 %.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Area {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(self) -> f64 {
        self.y + self.height
    }

    /// The smallest box that holds both.
    pub fn around(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        Self::new(x, y, right - x, bottom - y)
    }

    /// A box of this size in the middle of this one.
    pub fn middle(self, width: f64, height: f64) -> Self {
        Self::new(
            self.x + (self.width - width) / 2.0,
            self.y + (self.height - height) / 2.0,
            width,
            height,
        )
    }

    /// Without `length` on each side.
    pub fn inside(self, length: f64) -> Self {
        Self::new(
            self.x + length,
            self.y + length,
            self.width - 2.0 * length,
            self.height - 2.0 * length,
        )
    }
}

/// How the lengths of the style become pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Units {
    pub scale: f64,
    /// Pixels of one cell of the drawings: always a whole number.
    pub cell: i32,
}

impl Units {
    pub fn new(scale: f64) -> Self {
        Self {
            scale,
            cell: ((2.0 * scale).round() as i32).max(1),
        }
    }

    /// One cell in the unit of the style.
    pub fn cell(self) -> f64 {
        f64::from(self.cell) / self.scale
    }

    pub fn pixels(self, length: f64) -> i32 {
        (length * self.scale).round() as i32
    }

    /// The edges are rounded, not the size: two boxes that touch each other still do.
    pub fn rect(self, area: Area) -> Rect {
        Rect::new(
            self.pixels(area.x),
            self.pixels(area.y),
            self.pixels(area.right()),
            self.pixels(area.bottom()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_covers_whole_pixels() {
        for (scale, cell) in [(1.0, 2), (1.25, 3), (1.5, 3), (1.75, 4), (2.0, 4), (3.0, 6)] {
            assert_eq!(Units::new(scale).cell, cell, "{scale}");
        }
    }

    #[test]
    fn neighbours_touch_at_every_scale() {
        for scale in [1.0, 1.1, 1.25, 1.5, 1.75, 2.0] {
            let units = Units::new(scale);
            let first = units.rect(Area::new(3.3, 0.0, 10.4, 7.0));
            let second = units.rect(Area::new(13.7, 0.0, 5.0, 7.0));
            assert_eq!(first.right, second.left, "{scale}");
        }
    }
}
