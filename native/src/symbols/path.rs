//! Reads the paths of SVG, as lines that follow each other.

use std::f64::consts::{PI, TAU};

pub type Point = (f64, f64);

/// Lines that follow a curve.
const STEPS: u32 = 12;

/// Reads the letters and the numbers of a path, which may follow each other without a space.
struct Reader<'a> {
    rest: &'a str,
}

impl Reader<'_> {
    fn skip(&mut self) {
        self.rest = self
            .rest
            .trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    }

    /// The letter that comes, if it is one.
    fn letter(&mut self) -> Option<char> {
        self.skip();
        let letter = self.rest.chars().next().filter(char::is_ascii_alphabetic)?;
        self.rest = &self.rest[1..];
        Some(letter)
    }

    fn number(&mut self) -> f64 {
        self.skip();
        let mut has_point = false;
        let end = self.rest.char_indices().find(|&(at, c)| match c {
            '-' | '+' => at > 0,
            '.' => std::mem::replace(&mut has_point, true),
            _ => !c.is_ascii_digit(),
        });
        let (number, rest) = self
            .rest
            .split_at(end.map_or(self.rest.len(), |(at, _)| at));
        self.rest = rest;
        number.parse().expect("a number in the path of an icon")
    }

    /// `0` or `1`, which the next number can touch.
    fn flag(&mut self) -> bool {
        self.skip();
        let is_set = self.rest.starts_with('1');
        self.rest = &self.rest[1..];
        is_set
    }

    fn is_over(&mut self) -> bool {
        self.skip();
        self.rest.is_empty()
    }
}

/// The path as lines.
pub fn contours(path: &str) -> Vec<Vec<Point>> {
    let mut reader = Reader { rest: path };
    let mut contours: Vec<Vec<Point>> = Vec::new();
    let mut place = (0.0, 0.0);
    let mut start = place;
    // The point that a smooth curve goes on from.
    let mut handle = place;
    let mut command = 'M';
    while !reader.is_over() {
        command = match (reader.letter(), command) {
            (Some(letter), _) => letter,
            // More points after a start are lines.
            (None, 'M') => 'L',
            (None, 'm') => 'l',
            (None, same) => same,
        };
        let base = if command.is_ascii_lowercase() {
            place
        } else {
            (0.0, 0.0)
        };
        let point = |reader: &mut Reader<'_>| {
            let x = reader.number();
            (base.0 + x, base.1 + reader.number())
        };
        if matches!(command, 'M' | 'm') {
            place = point(&mut reader);
            start = place;
            handle = place;
            contours.push(vec![place]);
            continue;
        }
        if matches!(command, 'Z' | 'z') {
            place = start;
            handle = place;
            if let Some(contour) = contours.last_mut() {
                contour.push(start);
            }
            continue;
        }
        // What follows a closed contour starts another one at the same place.
        if contours.last().is_none_or(|contour| {
            contour.len() > 1 && contour.first() == contour.last() && place == start
        }) {
            contours.push(vec![place]);
        }
        let line = contours.last_mut().expect("a contour");
        let from = place;
        let former = handle;
        match command.to_ascii_uppercase() {
            'L' => place = point(&mut reader),
            'H' => place.0 = base.0 + reader.number(),
            'V' => place.1 = base.1 + reader.number(),
            'C' | 'S' => {
                let first = if command.eq_ignore_ascii_case(&'S') {
                    (2.0 * from.0 - former.0, 2.0 * from.1 - former.1)
                } else {
                    point(&mut reader)
                };
                let second = point(&mut reader);
                place = point(&mut reader);
                handle = second;
                curve(line, [from, first, second, place]);
                continue;
            }
            'Q' => {
                let middle = point(&mut reader);
                place = point(&mut reader);
                let toward = |end: Point| {
                    let part = |end: f64, middle: f64| end + (middle - end) * 2.0 / 3.0;
                    (part(end.0, middle.0), part(end.1, middle.1))
                };
                curve(line, [from, toward(from), toward(place), place]);
            }
            'A' => {
                let radii = (reader.number(), reader.number());
                let turn = reader.number();
                debug_assert!(turn == 0.0, "an icon with a turned arc");
                let (is_large, is_clockwise) = (reader.flag(), reader.flag());
                place = point(&mut reader);
                arc(line, from, place, radii, (is_large, is_clockwise));
            }
            unknown => unreachable!("{unknown} in the path of an icon"),
        }
        handle = place;
        line.push(place);
    }
    contours
}

fn curve(line: &mut Vec<Point>, [start, first, second, end]: [Point; 4]) {
    for step in 1..=STEPS {
        let part = f64::from(step) / f64::from(STEPS);
        let rest = 1.0 - part;
        let at = |start: f64, first: f64, second: f64, end: f64| {
            rest.powi(3) * start
                + 3.0 * rest * rest * part * first
                + 3.0 * rest * part * part * second
                + part.powi(3) * end
        };
        line.push((
            at(start.0, first.0, second.0, end.0),
            at(start.1, first.1, second.1, end.1),
        ));
    }
}

/// As the rules of SVG find its middle from its ends.
fn arc(line: &mut Vec<Point>, from: Point, to: Point, radii: Point, flags: (bool, bool)) {
    let half = ((from.0 - to.0) / 2.0, (from.1 - to.1) / 2.0);
    let reach = (half.0 / radii.0).powi(2) + (half.1 / radii.1).powi(2);
    if reach == 0.0 {
        return;
    }
    // Radii that are too short grow until the arc touches both ends.
    let (rx, ry) = (
        radii.0 * reach.sqrt().max(1.0),
        radii.1 * reach.sqrt().max(1.0),
    );
    let reach = reach.min(1.0);
    let side = if flags.0 == flags.1 { -1.0 } else { 1.0 };
    let away = side * ((1.0 - reach) / reach).sqrt();
    let shift = (away * rx * half.1 / ry, -away * ry * half.0 / rx);
    let middle = (
        shift.0 + f64::midpoint(from.0, to.0),
        shift.1 + f64::midpoint(from.1, to.1),
    );
    let angle = |place: Point| ((place.1 - middle.1) / ry).atan2((place.0 - middle.0) / rx);
    let start = angle(from);
    let mut whole = angle(to) - start;
    if flags.1 && whole < 0.0 {
        whole += TAU;
    } else if !flags.1 && whole > 0.0 {
        whole -= TAU;
    }
    let steps = (whole.abs() / PI * f64::from(STEPS)).ceil().max(1.0) as u32;
    for step in 1..=steps {
        let angle = start + whole * f64::from(step) / f64::from(steps);
        line.push((middle.0 + rx * angle.cos(), middle.1 + ry * angle.sin()));
    }
}
