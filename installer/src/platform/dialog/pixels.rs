//! The drawings, on whole pixels. The texts belong to each system.

use super::{
    art::{Drawing, ICON_SIDE, Icon},
    canvas::Canvas,
    colors::{Color, mix},
    page::Area,
};

impl Canvas {
    /// `strength` parts of the colour out of 255. What is out of the picture is left out.
    fn blend(&mut self, area: Area, color: Color, strength: u32) {
        let (width, height) = self.size();
        let columns =
            area.x.clamp(0, width) as usize..(area.x + area.width).clamp(0, width) as usize;
        let lines = area.y.clamp(0, height)..(area.y + area.height).clamp(0, height);
        if columns.is_empty() || lines.is_empty() || strength == 0 {
            return;
        }
        let pixels = self.pixels();
        for line in lines {
            let start = (line * width) as usize;
            let line = &mut pixels[start + columns.start..start + columns.end];
            if strength == 255 {
                line.fill(color);
                continue;
            }
            for pixel in line {
                *pixel = mix(*pixel, color, strength);
            }
        }
    }

    pub fn fill(&mut self, area: Area, color: Color) {
        self.blend(area, color, 255);
    }

    /// A rectangle with a border of one cell, whose corners are cut by one cell.
    pub fn card(&mut self, area: Area, cell: i32, fill: Color, border: Color) {
        let wide = Area {
            y: area.y + cell,
            height: area.height - 2 * cell,
            ..area
        };
        let high = Area {
            x: area.x + cell,
            width: area.width - 2 * cell,
            ..area
        };
        self.fill(wide, border);
        self.fill(high, border);
        self.fill(area.grown(-cell), fill);
        for x in [area.x + cell, area.x + area.width - 2 * cell] {
            for y in [area.y + cell, area.y + area.height - 2 * cell] {
                let corner = Area {
                    x,
                    y,
                    width: cell,
                    height: cell,
                };
                self.fill(corner, border);
            }
        }
    }

    /// `side` is the size of one pixel of the drawing.
    pub fn drawing(&mut self, drawing: &Drawing, frame: usize, x: i32, y: i32, side: i32) {
        for (index, color) in drawing.colors_of(frame).enumerate() {
            let index = index as i32;
            let place = Area {
                x: x + index % drawing.width * side,
                y: y + index / drawing.width * side,
                width: side,
                height: side,
            };
            self.blend(place, color & 0xff_ffff, color >> 24);
        }
    }

    pub fn icon(&mut self, icon: &Icon, (x, y): (i32, i32), side: i32, color: Color) {
        for (index, &strength) in icon.iter().enumerate() {
            let index = index as i32;
            let place = Area {
                x: x + index % ICON_SIDE * side,
                y: y + index / ICON_SIDE * side,
                width: side,
                height: side,
            };
            self.blend(place, color, [0, 110, 255][usize::from(strength.min(2))]);
        }
    }
}
