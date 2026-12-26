//! The pixels, and the few ways to change them. Nothing is smoothed except the letters. See `smooth` for the simple style.

use crate::{
    fonts::{Glyph, ramp::Ramp},
    geometry::Rect,
    pictures::Picture,
    smooth::Round,
    theme::{Color, faded},
};

/// A part of the window, as pixels that hold alpha, red, green and blue from the highest byte. Red, green and
/// blue are already multiplied by alpha: this is what the systems expect.
pub struct Canvas<'a> {
    pixels: &'a mut [u32],
    area: Rect,
}

/// Where a mark may be drawn. Its left and right edges can fade over some pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clip {
    pub area: Rect,
    pub fade_left: i32,
    pub fade_right: i32,
}

impl Clip {
    pub const fn sharp(area: Rect) -> Self {
        Self {
            area,
            fade_left: 0,
            fade_right: 0,
        }
    }

    /// What is left of a mark at `x`, from 0 to 1.
    pub fn strength(self, x: i32) -> f64 {
        let part = |distance: i32, fade: i32| {
            if distance >= fade {
                1.0
            } else {
                (f64::from(distance) + 0.5) / f64::from(fade)
            }
        };
        part(x - self.area.left, self.fade_left) * part(self.area.right - 1 - x, self.fade_right)
    }

    const fn is_sharp(self) -> bool {
        self.fade_left == 0 && self.fade_right == 0
    }
}

/// Where a picture can be seen, and how much.
#[derive(Clone, Copy)]
pub struct Shown {
    pub clip: Clip,
    pub strength: f64,
    /// What cuts it.
    pub frame: Option<Round>,
    /// Its colours are half as strong.
    pub is_pale: bool,
}

impl<'a> Canvas<'a> {
    /// `pixels` holds `area`, line after line.
    pub fn new(pixels: &'a mut [u32], area: Rect) -> Self {
        assert_eq!(
            pixels.len(),
            area.width().max(0) as usize * area.height().max(0) as usize
        );
        Self { pixels, area }
    }

    pub const fn area(&self) -> Rect {
        self.area
    }

    /// The pixels from `left` to `right` on a line. They must be inside.
    pub fn row(&mut self, y: i32, left: i32, right: i32) -> &mut [u32] {
        let start = (y - self.area.top) as usize * self.area.width() as usize;
        let left_index = start + (left - self.area.left) as usize;
        &mut self.pixels[left_index..left_index + (right - left) as usize]
    }

    pub fn fill(&mut self, rect: Rect, color: Color, clip: Clip) {
        let rect = rect.common(clip.area).common(self.area);
        if rect.is_empty() {
            return;
        }
        for y in rect.top..rect.bottom {
            let row = self.row(y, rect.left, rect.right);
            if clip.is_sharp() && color >> 24 == 0xff {
                row.fill(color);
            } else if clip.is_sharp() {
                row.iter_mut()
                    .for_each(|pixel| *pixel = over(*pixel, color));
            } else {
                for (x, pixel) in (rect.left..).zip(row) {
                    *pixel = over(*pixel, faded(color, clip.strength(x)));
                }
            }
        }
    }

    /// Takes away what was drawn: what is behind the picture is seen.
    pub fn erase(&mut self, rect: Rect) {
        let rect = rect.common(self.area);
        for y in rect.top..rect.bottom.max(rect.top) {
            self.row(y, rect.left, rect.right.max(rect.left)).fill(0);
        }
    }

    /// Draws a picture. Each of its pixels becomes a square of `cell` pixels.
    pub fn picture(&mut self, picture: &Picture, corner: (i32, i32), cell: i32, shown: Shown) {
        let whole = Rect::new(
            corner.0,
            corner.1,
            corner.0 + picture.width * cell,
            corner.1 + picture.height * cell,
        );
        let rect = whole.common(shown.clip.area).common(self.area);
        if rect.is_empty() {
            return;
        }
        for y in rect.top..rect.bottom {
            let line = (y - corner.1) / cell * picture.width;
            let row = self.row(y, rect.left, rect.right);
            for (x, pixel) in (rect.left..).zip(row) {
                let color = picture.pixels[(line + (x - corner.0) / cell) as usize];
                let mut strength = shown.strength * shown.clip.strength(x);
                if let Some(frame) = shown.frame {
                    strength *= frame.covers(x, y);
                }
                let color = if shown.is_pale { paled(color) } else { color };
                *pixel = if color >> 24 == 0xff && strength >= 1.0 {
                    color
                } else {
                    mixed(*pixel, color, strength)
                };
            }
        }
    }

    /// Draws a letter whose origin is at `x` on the line `y`.
    pub fn glyph(
        &mut self,
        glyph: &Glyph,
        (x, y): (i32, i32),
        color: Color,
        clips: [Clip; 2],
        ramp: &Ramp,
    ) {
        let (left, top) = (x + glyph.left, y + glyph.top);
        let whole = Rect::new(
            left,
            top,
            left + glyph.width as i32,
            top + glyph.height as i32,
        );
        let rect = whole
            .common(clips[0].area)
            .common(clips[1].area)
            .common(self.area);
        if rect.is_empty() {
            return;
        }
        for y in rect.top..rect.bottom {
            let start = (y - top) as usize * glyph.width + (rect.left - left) as usize;
            let covered = &glyph.coverage[start..start + rect.width() as usize];
            let row = self.row(y, rect.left, rect.right);
            for ((x, pixel), &covered) in (rect.left..).zip(row).zip(covered) {
                if covered > 0 {
                    let strength = clips[0].strength(x) * clips[1].strength(x);
                    let strength = strength * f64::from(ramp[usize::from(covered)]) / 255.0;
                    *pixel = over(*pixel, faded(color, strength));
                }
            }
        }
    }
}

/// `color`, already multiplied by its alpha, drawn on a pixel with a part of its strength.
fn mixed(pixel: u32, color: u32, strength: f64) -> u32 {
    let strength = (strength * 255.0).round() as u32;
    let alpha = (color >> 24) * strength / 255;
    let part = |shift: u32| {
        let new = (color >> shift & 0xff) * strength;
        let old = (pixel >> shift & 0xff) * (255 - alpha);
        ((new + old + 127) / 255).min(255) << shift
    };
    part(24) | part(16) | part(8) | part(0)
}

/// Halfway to the grey that is as light, as `saturate(0.5)` of CSS does.
fn paled(color: u32) -> u32 {
    let [alpha, red, green, blue] = color.to_be_bytes().map(u32::from);
    let grey = (213 * red + 715 * green + 72 * blue) / 1000;
    let part = |part: u32| u32::midpoint(part, grey);
    alpha << 24 | part(red) << 16 | part(green) << 8 | part(blue)
}

/// `color` drawn on a pixel.
pub fn over(pixel: u32, color: Color) -> u32 {
    let alpha = color >> 24;
    let part = |shift: u32, strength: u32| {
        let new = (color >> shift & 0xff) * strength;
        let old = (pixel >> shift & 0xff) * (255 - alpha);
        ((new + old + 127) / 255).min(255) << shift
    };
    part(16, alpha) | part(8, alpha) | part(0, alpha) | {
        let old = (pixel >> 24) * (255 - alpha);
        (alpha + (old + 127) / 255).min(255) << 24
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_mixed_with_what_is_below() {
        assert_eq!(over(0xffff_ffff, 0xff12_3456), 0xff12_3456);
        assert_eq!(over(0xff12_3456, 0x0000_0000), 0xff12_3456);
        assert_eq!(over(0xffff_ffff, 0x8000_0000), 0xff7f_7f7f);
        assert_eq!(over(0, 0x80ff_ffff), 0x8080_8080);
    }

    #[test]
    fn nothing_is_drawn_outside() {
        let mut pixels = [0; 9];
        let mut canvas = Canvas::new(&mut pixels, Rect::new(10, 10, 13, 13));
        let clip = Clip::sharp(Rect::new(0, 11, 12, 99));
        canvas.fill(Rect::new(-5, -5, 50, 50), 0xffff_ffff, clip);
        let white = 0xffff_ffff;
        assert_eq!(pixels, [0, 0, 0, white, white, 0, white, white, 0]);
    }
}
