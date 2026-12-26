//! The shapes of the simple style, whose edges are smooth.

use crate::{
    canvas::{Canvas, Clip, over},
    geometry::Rect,
    theme::{Color, faded},
};

/// A box with round corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Round {
    pub area: Rect,
    /// In pixels, like the other lengths.
    pub radius: f64,
}

/// The light that a box keeps from what is under it. Nothing is drawn behind the box itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    pub of: Round,
    /// How far down it falls.
    pub shift: f64,
    pub blur: f64,
}

impl Round {
    /// How far a point is from the edge. It is negative inside.
    fn distance(self, x: f64, y: f64) -> f64 {
        let Rect {
            left,
            top,
            right,
            bottom,
        } = self.area;
        let beyond = |place: f64, start: i32, end: i32| {
            let half = f64::from(end - start) / 2.0;
            (place - f64::from(start) - half).abs() - half + self.radius
        };
        let (dx, dy) = (beyond(x, left, right), beyond(y, top, bottom));
        dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - self.radius
    }

    /// How much of a pixel is inside, from 0 to 1.
    pub fn covers(self, x: i32, y: i32) -> f64 {
        let edge = self.radius.ceil() as i32 + 1;
        let all = self.area;
        // Most of a page is far from the corners.
        if (x >= all.left + edge && x < all.right - edge) && (y >= all.top && y < all.bottom) {
            return 1.0;
        }
        let distance = self.distance(f64::from(x) + 0.5, f64::from(y) + 0.5);
        (0.5 - distance).clamp(0.0, 1.0)
    }

    fn inside(self, length: i32) -> Self {
        let Rect {
            left,
            top,
            right,
            bottom,
        } = self.area;
        Self {
            area: Rect::new(left + length, top + length, right - length, bottom - length),
            radius: (self.radius - f64::from(length)).max(0.0),
        }
    }
}

impl Shadow {
    fn covers(self, x: i32, y: i32) -> f64 {
        // How far the light spreads: CSS calls twice this length the blur.
        let spread = self.blur / 2.0;
        let place = (f64::from(x) + 0.5, f64::from(y) + 0.5 - self.shift);
        let distance = self.of.distance(place.0, place.1) / spread;
        // Close to the sum of a bell curve, which has no simple form.
        let part = 1.0 / (1.0 + (1.6 * distance + 0.07 * distance.powi(3)).exp());
        part * (1.0 - self.of.covers(x, y))
    }

    /// All that it can darken.
    pub fn area(self) -> Rect {
        let (reach, shift) = (self.blur.ceil() as i32 + 1, self.shift.ceil() as i32);
        let Rect {
            left,
            top,
            right,
            bottom,
        } = self.of.area;
        Rect::new(
            left - reach,
            top - reach + shift.min(0),
            right + reach,
            bottom + reach + shift.max(0),
        )
    }
}

impl Canvas<'_> {
    pub fn round(&mut self, shape: Round, color: Color, clip: Clip) {
        let edge = shape.radius.ceil() as i32 + 1;
        self.shade(shape.area, edge, color, clip, |x, y| shape.covers(x, y));
    }

    /// A line of whole pixels along the edge of a box, inside of it.
    pub fn ring(&mut self, shape: Round, line: i32, color: Color, clip: Clip) {
        let inner = shape.inside(line);
        let edge = (shape.radius.ceil() as i32).max(line) + 1;
        self.shade(shape.area, edge, color, clip, |x, y| {
            shape.covers(x, y) - inner.covers(x, y)
        });
    }

    pub fn shadow(&mut self, shadow: Shadow, color: Color, clip: Clip) {
        let edge = shadow.of.area.left - shadow.area().left + shadow.of.radius.ceil() as i32;
        let edge = edge + shadow.blur.ceil() as i32;
        self.shade(shadow.area(), edge, color, clip, |x, y| shadow.covers(x, y));
    }

    /// Between both edges of a line, all the pixels have the same strength.
    fn shade(
        &mut self,
        whole: Rect,
        edge: i32,
        color: Color,
        clip: Clip,
        strength: impl Fn(i32, i32) -> f64,
    ) {
        let rect = whole.common(clip.area).common(self.area());
        if rect.is_empty() {
            return;
        }
        let middle = (whole.left + edge, whole.right - edge);
        for y in rect.top..rect.bottom {
            let same = strength(i32::midpoint(whole.left, whole.right), y);
            let mut x = rect.left;
            while x < rect.right {
                let is_middle = x >= middle.0 && x < middle.1;
                let end = if is_middle {
                    middle.1.min(rect.right)
                } else {
                    x + 1
                };
                let part = if is_middle { same } else { strength(x, y) };
                if part > 0.0 {
                    for (x, pixel) in (x..).zip(self.row(y, x, end)) {
                        *pixel = over(*pixel, faded(color, part * clip.strength(x)));
                    }
                }
                x = end;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: i32 = 40;

    fn drawn(draw: impl Fn(&mut Canvas<'_>, Clip)) -> Vec<u32> {
        let all = Rect::new(0, 0, SIZE, SIZE);
        let mut pixels = vec![0xffff_ffff; (SIZE * SIZE) as usize];
        draw(&mut Canvas::new(&mut pixels, all), Clip::sharp(all));
        pixels
    }

    fn at(pixels: &[u32], x: i32, y: i32) -> u32 {
        pixels[(y * SIZE + x) as usize] & 0xff
    }

    const SHAPE: Round = Round {
        area: Rect::new(5, 5, 35, 25),
        radius: 8.0,
    };

    #[test]
    fn corners_are_smooth_and_edges_are_sharp() {
        let pixels = drawn(|canvas, clip| canvas.round(SHAPE, 0xff00_0000, clip));
        assert_eq!((at(&pixels, 20, 4), at(&pixels, 20, 5)), (255, 0));
        assert_eq!((at(&pixels, 5, 15), at(&pixels, 34, 15)), (0, 0));
        assert_eq!((at(&pixels, 5, 5), at(&pixels, 34, 24)), (255, 255));
        let edge: Vec<u32> = (5..13).map(|x| at(&pixels, x, 6)).collect();
        assert!(edge.iter().any(|&part| part > 20 && part < 235), "{edge:?}");
        assert!(edge.is_sorted_by(|one, other| one >= other), "{edge:?}");
        let ring = drawn(|canvas, clip| canvas.ring(SHAPE, 1, 0xff00_0000, clip));
        assert_eq!((at(&ring, 20, 5), at(&ring, 20, 6)), (0, 255));
        assert_eq!((at(&ring, 5, 15), at(&ring, 6, 15)), (0, 255));
    }

    #[test]
    fn a_shadow_gets_weaker_around_its_box_and_leaves_it_empty() {
        let shadow = Shadow {
            of: SHAPE,
            shift: 1.0,
            blur: 6.0,
        };
        let pixels = drawn(|canvas, clip| canvas.shadow(shadow, 0xff00_0000, clip));
        assert_eq!(at(&pixels, 20, 15), 255, "nothing behind the box");
        let under: Vec<u32> = (25..33).map(|y| at(&pixels, 20, y)).collect();
        assert!(
            under.is_sorted_by(|one, other| one <= other) && under[0] < 160,
            "{under:?}"
        );
        assert!(at(&pixels, 20, 4) > under[0], "it falls down");
        assert!(at(&pixels, 20, 39) > 250);
    }
}
