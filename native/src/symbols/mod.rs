//! Turns the path of an icon of the simple style into pixels.

mod path;

use ab_glyph_rasterizer::{Rasterizer, point};

use crate::{art::Symbol, fonts::Glyph};
use path::{Point, contours};

/// In a square of `size` pixels.
pub fn draw(symbol: &Symbol, size: i32) -> Glyph {
    let scale = f64::from(size) / symbol.side;
    let mut contours = contours(symbol.path);
    for place in contours.iter_mut().flatten() {
        *place = (place.0 * scale, place.1 * scale);
    }
    let side = size.max(0) as usize;
    let coverage = if symbol.line > 0.0 {
        traced(&contours, side, symbol.line * scale)
    } else {
        filled(&contours, side)
    };
    Glyph {
        left: 0,
        top: 0,
        width: side,
        height: side,
        coverage,
    }
}

fn covered(part: f64) -> u8 {
    (part.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn filled(contours: &[Vec<Point>], side: usize) -> Vec<u8> {
    let mut pixels = Rasterizer::new(side, side);
    let place = |place: Point| point(place.0 as f32, place.1 as f32);
    for contour in contours {
        let next = contour.iter().cycle().skip(1);
        for (&from, &to) in contour.iter().zip(next) {
            pixels.draw_line(place(from), place(to));
        }
    }
    let mut coverage = vec![0; side * side];
    pixels.for_each_pixel(|index, part| coverage[index] = covered(part.into()));
    coverage
}

/// A line with round ends and round corners.
fn traced(contours: &[Vec<Point>], side: usize, width: f64) -> Vec<u8> {
    let mut coverage = Vec::with_capacity(side * side);
    for y in 0..side {
        for x in 0..side {
            let middle = (x as f64 + 0.5, y as f64 + 0.5);
            let lines = contours.iter().flat_map(|contour| contour.windows(2));
            let nearest = lines.fold(f64::MAX, |nearest, line| {
                nearest.min(distance(middle, line[0], line[1]))
            });
            coverage.push(covered(width / 2.0 + 0.5 - nearest));
        }
    }
    coverage
}

/// From a point to a line that has two ends.
fn distance(from: Point, start: Point, end: Point) -> f64 {
    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
    let whole = dx * dx + dy * dy;
    let along = if whole > 0.0 {
        ((from.0 - start.0) * dx + (from.1 - start.1) * dy) / whole
    } else {
        0.0
    };
    let along = along.clamp(0.0, 1.0);
    (from.0 - start.0 - along * dx).hypot(from.1 - start.1 - along * dy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::icons::symbols;

    fn share(glyph: &Glyph) -> f64 {
        let whole: f64 = glyph.coverage.iter().map(|&part| f64::from(part)).sum();
        whole / 255.0 / glyph.coverage.len() as f64
    }

    #[test]
    fn a_path_is_filled_or_followed() {
        let square = |line| Symbol {
            side: 10.0,
            line,
            path: "M2 2h6v6H2z",
        };
        assert!((share(&draw(&square(0.0), 20)) - 0.36).abs() < 0.001);
        // Four lines of 6 by 1, and round corners.
        assert!((share(&draw(&square(1.0), 40)) - 0.24).abs() < 0.01);
        let round = Symbol {
            side: 10.0,
            line: 0.0,
            path: "M10 5a5 5 0 1 1-10 0 5 5 0 0 1 10 0",
        };
        assert!((share(&draw(&round, 40)) - std::f64::consts::PI / 4.0).abs() < 0.01);
    }

    #[test]
    fn a_hole_in_an_icon_stays_empty() {
        // The four squares of the view of every tab have an empty middle.
        let glyph = draw(&symbols::GRID, 20);
        let at = |x: usize, y: usize| glyph.coverage[y * 20 + x];
        assert_eq!((at(5, 5), at(14, 14), at(10, 10)), (0, 0, 0));
        assert!(at(5, 2) > 200 && at(14, 17) > 200);
        // The slash over the eye is a line.
        let glyph = draw(&symbols::EYE_SLASH, 20);
        assert!(glyph.coverage[5 * 20 + 5] > 120 && glyph.coverage[0] == 0);
    }
}
