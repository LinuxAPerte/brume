//! Writes a scene with the lengths of the style.

use std::rc::Rc;

use crate::{
    art::Icon,
    brush::{RADIUS, RADIUS_LARGE},
    canvas::Clip,
    fonts::{ADVANCE, Fonts},
    gallery::Gallery,
    geometry::{Area, Rect, Units},
    interface::View,
    pictures::Picture,
    scene::{Id, Mark, Paint, Part, Role, Scene, Text},
    scrolls::Scrolls,
    smooth::Round,
    state::State,
    texts::Texts,
    theme::{Color, Colors, faded},
};

/// Size and height of the usual line.
pub const SIZE: f64 = 13.0;
pub const LINE: f64 = 20.0;

pub struct Pen<'a> {
    pub units: Units,
    pub colors: Colors,
    pub texts: Texts,
    pub state: &'a State,
    pub view: &'a View,
    pub gallery: &'a Gallery,
    pub fonts: &'a Fonts,
    pub scene: Scene,
    /// Milliseconds before something drawn here changes by itself.
    pub next_move: Option<u32>,
    /// Filled while things are drawn.
    pub scrolls: Scrolls,
    pub clip: Clip,
    /// The pictures are cut by it: a page has round corners in the simple style.
    pub frame: Option<Round>,
    /// What is drawn is weaker below 1.
    pub strength: f64,
    /// The button of the downloads, when it is on the screen.
    pub anchor: Option<Area>,
    /// The box where the user types.
    pub field: Option<Area>,
    /// Size of the window.
    pub width: f64,
    pub height: f64,
    /// The window leaves little room to the bars.
    pub is_narrow: bool,
}

/// How a text is written.
#[derive(Clone, Copy)]
pub struct Ink {
    pub color: Color,
    pub weight: u16,
    pub size: f64,
    pub line: f64,
    /// The side that fades when the text is too long.
    pub is_cut_left: bool,
}

pub fn width(text: &str, size: f64) -> f64 {
    text.chars().count() as f64 * ADVANCE * size
}

impl Pen<'_> {
    pub fn cell(&self) -> f64 {
        self.units.cell()
    }

    /// Something moves by itself, and changes in this time.
    pub fn wake_in(&mut self, milliseconds: u32) {
        let next = self
            .next_move
            .map_or(milliseconds, |next| next.min(milliseconds));
        self.next_move = Some(next.max(1));
    }

    /// The step of what moves at each fifth of a second, from 0 to 3. It stays the same when nobody is there.
    pub fn beat(&mut self) -> u32 {
        if self.view.is_resting {
            return 0;
        }
        const STEP: u64 = 200;
        self.wake_in((STEP - self.view.now % STEP) as u32);
        (self.view.now / STEP % 4) as u32
    }

    /// Side of the usual icons.
    pub fn icon_side(&self) -> f64 {
        if self.is_smooth() {
            20.0
        } else {
            12.0 * self.cell()
        }
    }

    pub fn ink(&self, color: Color) -> Ink {
        if self.is_smooth() {
            return self.plain(color);
        }
        self.cell_ink(color)
    }

    /// In the letters of Brume.
    pub fn cell_ink(&self, color: Color) -> Ink {
        Ink {
            color,
            weight: self.colors.weight,
            size: SIZE,
            line: LINE,
            is_cut_left: false,
        }
    }

    pub fn mark(&mut self, area: Rect, paint: Paint) {
        if !area.common(self.clip.area).is_empty() {
            self.scene.marks.push(Mark {
                area,
                clip: self.clip,
                paint,
            });
        }
    }

    fn fill_pixels(&mut self, area: Rect, color: Color) {
        self.mark(area, Paint::Fill(faded(color, self.strength)));
    }

    pub fn fill(&mut self, area: Area, color: Color) {
        self.fill_pixels(self.units.rect(area), color);
    }

    /// Shows the field of the system, which is under the panel.
    pub fn hole(&mut self, area: Rect) {
        self.mark(area, Paint::Hole);
    }

    /// A box whose corners are cut by one cell.
    pub fn notched(&mut self, area: Area, color: Color) {
        if self.is_smooth() {
            return self.round(area, RADIUS, color);
        }
        let rect = self.units.rect(area);
        self.notched_pixels(rect, color);
    }

    fn notched_pixels(&mut self, all: Rect, color: Color) {
        let cell = self.units.cell;
        let row = |left, top, right, bottom| Rect::new(left, top, right, bottom);
        self.fill_pixels(
            row(all.left + cell, all.top, all.right - cell, all.top + cell),
            color,
        );
        self.fill_pixels(
            row(all.left, all.top + cell, all.right, all.bottom - cell),
            color,
        );
        self.fill_pixels(
            row(
                all.left + cell,
                all.bottom - cell,
                all.right - cell,
                all.bottom,
            ),
            color,
        );
    }

    /// A box whose corners are cut in two steps, as large as the ones of the panels: it is their shadow.
    pub fn rounded(&mut self, area: Area, color: Color) {
        if self.is_smooth() {
            let shift = 2.0 * self.cell();
            let panel = Area::new(area.x - shift, area.y - shift, area.width, area.height);
            return self.shadow(panel, RADIUS_LARGE, 1.0, 4.0);
        }
        let rect = self.units.rect(area);
        self.rounded_pixels(rect, color);
    }

    fn rounded_pixels(&mut self, all: Rect, color: Color) {
        let cell = self.units.cell;
        // How far each row of cells starts from the edge, from the top.
        for (row, inset) in [(0, 2), (1, 1)] {
            let (near, far) = (row * cell, (row + 1) * cell);
            let (left, right) = (all.left + inset * cell, all.right - inset * cell);
            self.fill_pixels(Rect::new(left, all.top + near, right, all.top + far), color);
            self.fill_pixels(
                Rect::new(left, all.bottom - far, right, all.bottom - near),
                color,
            );
        }
        let middle = Rect::new(
            all.left,
            all.top + 2 * cell,
            all.right,
            all.bottom - 2 * cell,
        );
        self.fill_pixels(middle, color);
    }

    /// The same with a border of one cell.
    pub fn rounded_frame(&mut self, area: Area, border: Color, inside: Color) {
        if self.is_smooth() {
            return self.lined(area, RADIUS_LARGE, border, inside);
        }
        let all = self.units.rect(area);
        let cell = self.units.cell;
        self.rounded_pixels(all, border);
        let inner = Rect::new(
            all.left + cell,
            all.top + cell,
            all.right - cell,
            all.bottom - cell,
        );
        self.notched_pixels(inner, inside);
    }

    /// A box with a border of one cell, which goes around the cut corners.
    pub fn framed(&mut self, area: Area, border: Color, inside: Color) {
        if self.is_smooth() {
            return self.lined(area, RADIUS, border, inside);
        }
        let all = self.units.rect(area);
        let cell = self.units.cell;
        let inner = Rect::new(
            all.left + cell,
            all.top + cell,
            all.right - cell,
            all.bottom - cell,
        );
        if self.strength < 1.0 {
            // The border would be seen through what is above it.
            self.outline(area, border);
            for left in [inner.left, inner.right - cell] {
                for top in [inner.top, inner.bottom - cell] {
                    self.fill_pixels(Rect::new(left, top, left + cell, top + cell), border);
                }
            }
        } else {
            self.notched_pixels(all, border);
        }
        self.notched_pixels(inner, inside);
    }

    /// The light on the edge of the tab in use: at the top, or on the left.
    pub fn lit(&mut self, area: Area, color: Color, is_left: bool) {
        let cell = self.units.cell;
        let all = self.units.rect(area);
        let (left, top) = (all.left + cell, all.top + cell);
        let (right, bottom) = (all.right - cell, all.bottom - cell);
        let bands = if is_left {
            [
                Rect::new(left + cell, top, left + 2 * cell, top + cell),
                Rect::new(left, top + cell, left + 2 * cell, bottom - cell),
                Rect::new(left + cell, bottom - cell, left + 2 * cell, bottom),
                // The shape of the light has the same cut corners.
                Rect::new(left + 2 * cell, top, left + 3 * cell, top + cell),
                Rect::new(left + 2 * cell, bottom - cell, left + 3 * cell, bottom),
            ]
        } else {
            [
                Rect::new(left + cell, top, right - cell, top + cell),
                Rect::new(left, top + cell, right, top + 2 * cell),
                Rect::default(),
                Rect::new(left, top + 2 * cell, left + cell, top + 3 * cell),
                Rect::new(right - cell, top + 2 * cell, right, top + 3 * cell),
            ]
        };
        for band in bands {
            self.fill_pixels(band, color);
        }
    }

    /// The outline of the part that has the keyboard.
    pub fn focus(&mut self, area: Area) {
        let cell = self.cell();
        self.outline(area.inside(-2.0 * cell), self.colors.lamp);
    }

    /// The edge of a box, one cell wide and inside of it.
    pub fn outline(&mut self, area: Area, color: Color) {
        if self.is_smooth() {
            return self.ring(area, RADIUS, 2.0, color);
        }
        let cell = self.units.cell;
        let all = self.units.rect(area);
        for edge in [
            Rect::new(all.left + cell, all.top, all.right - cell, all.top + cell),
            Rect::new(
                all.left + cell,
                all.bottom - cell,
                all.right - cell,
                all.bottom,
            ),
            Rect::new(all.left, all.top + cell, all.left + cell, all.bottom - cell),
            Rect::new(
                all.right - cell,
                all.top + cell,
                all.right,
                all.bottom - cell,
            ),
        ] {
            self.fill_pixels(edge, color);
        }
    }

    /// An icon whose cells are whole pixels, in the middle of `area`.
    pub fn icon(&mut self, icon: &'static Icon, area: Area, color: Color) {
        if self.is_smooth() {
            let side = if icon.size < 12 { 16.0 } else { 20.0 };
            return self.symbol(icon.symbol, area, side, color);
        }
        let size = f64::from(icon.size) * self.cell();
        let place = area.middle(size, size);
        let (left, top) = (self.units.pixels(place.x), self.units.pixels(place.y));
        let pixels = icon.size * self.units.cell;
        self.mark(
            Rect::new(left, top, left + pixels, top + pixels),
            Paint::Icon {
                icon,
                color: faded(color, self.strength),
                cell: self.units.cell,
            },
        );
    }

    /// A picture whose pixels are squares of `cell` pixels of the screen, from a corner.
    pub fn picture(&mut self, picture: &Rc<Picture>, x: f64, y: f64, cell: i32) {
        self.framed_picture(picture, (x, y), cell, (self.frame, false));
    }

    /// The same in a frame of its own, and pale when it is about something that sleeps.
    pub fn framed_picture(
        &mut self,
        picture: &Rc<Picture>,
        (x, y): (f64, f64),
        cell: i32,
        (frame, is_pale): (Option<Round>, bool),
    ) {
        let (left, top) = (self.units.pixels(x), self.units.pixels(y));
        self.mark(
            Rect::new(
                left,
                top,
                left + picture.width * cell,
                top + picture.height * cell,
            ),
            Paint::Picture {
                picture: picture.clone(),
                cell,
                strength: self.strength,
                frame,
                is_pale,
            },
        );
    }

    /// One line, in the middle of the height of `area`. It fades at the end when it is too long.
    pub fn text(&mut self, text: &str, area: Area, ink: Ink) {
        if text.is_empty() || area.width <= 0.0 {
            return;
        }
        let ink = self.styled(ink);
        let scale = self.units.scale;
        let whole = self.fonts.width(text, ink.weight, ink.size);
        let rect = self.units.rect(area);
        // A part of a pixel is not a reason to cut.
        let is_long = whole > area.width + 0.5 / scale;
        let fade = if is_long { self.units.pixels(16.0) } else { 0 };
        let clip = Clip {
            area: rect,
            fade_left: if ink.is_cut_left { fade } else { 0 },
            fade_right: if ink.is_cut_left { 0 } else { fade },
        };
        let start = if ink.is_cut_left && is_long {
            area.right() - whole
        } else {
            area.x
        };
        let top = area.y + (area.height - ink.line) / 2.0;
        let base = (top * scale).round() + self.fonts.base(ink.weight, ink.size, ink.line, scale);
        // Only the letters that can be seen.
        let shown: Rc<str> = if is_long && !ink.is_cut_left {
            let mut left = area.width;
            let end = text.char_indices().find(|&(_, letter)| {
                let is_out = left < 0.0;
                left -= self.fonts.advance(letter, ink.weight) * ink.size;
                is_out
            });
            text[..end.map_or(text.len(), |(end, _)| end)].into()
        } else {
            text.into()
        };
        self.mark(
            rect,
            Paint::Text(Text {
                text: shown,
                color: faded(ink.color, self.strength),
                weight: ink.weight,
                size: ink.size * scale,
                x: start * scale,
                base: base as i32,
                clip,
            }),
        );
    }

    /// One line that ends with three dots when it is too long.
    pub fn shortened(&mut self, text: &str, area: Area, ink: Ink) {
        if self.is_smooth() {
            let text = self.fitting(text, area.width, self.styled(ink));
            return self.text(&text, area, ink);
        }
        let letter = ADVANCE * ink.size;
        let room = ((area.width + 0.5 / self.units.scale) / letter).max(0.0) as usize;
        if text.chars().count() <= room {
            return self.text(text, area, ink);
        }
        let start: String = text.chars().take(room.saturating_sub(1)).collect();
        self.text(&format!("{start}…"), area, ink);
    }

    /// Declares something that can be used.
    pub fn part(&mut self, id: Id, area: Area, role: Role, name: String) -> &mut Part {
        let area = self.units.rect(area).common(self.clip.area);
        self.scene.parts.push(Part {
            id,
            area,
            role,
            name,
            value: String::new(),
            is_enabled: true,
            is_selected: false,
            has_keyboard: false,
        });
        self.scene.parts.last_mut().expect("the part just added")
    }

    /// The colour behind something that the mouse uses, if any.
    pub fn behind(&self, id: Id, is_open: bool) -> Option<Color> {
        if self.view.pressed == Some(id) && self.view.hover == Some(id) {
            Some(self.colors.press)
        } else if self.view.hover == Some(id) || is_open {
            Some(self.colors.hover)
        } else {
            None
        }
    }
}
