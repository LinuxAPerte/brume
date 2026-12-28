//! A picture in memory, where the drawings keep whole pixels, and which goes to the screen at once.

use gtk::{cairo, pango};

use super::{colors::Color, page::Area};

#[derive(Clone, Copy, PartialEq)]
pub enum Flow {
    Wrapped,
    Centered,
}

pub const WRAPPED: Flow = Flow::Wrapped;
pub const CENTERED: Flow = Flow::Centered;

pub struct Canvas {
    width: i32,
    height: i32,
    pixels: Vec<u32>,
}

impl Canvas {
    pub fn new(width: i32, height: i32) -> Self {
        let count = usize::try_from(width).unwrap_or(0) * usize::try_from(height).unwrap_or(0);
        Self {
            width,
            height,
            pixels: vec![0; count],
        }
    }

    pub fn size(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        &mut self.pixels
    }

    fn surface(&self) -> Result<cairo::ImageSurface, cairo::Error> {
        let mut bytes = vec![0; self.pixels.len() * 4];
        for (bytes, pixel) in bytes.as_chunks_mut().0.iter_mut().zip(&self.pixels) {
            *bytes = pixel.to_ne_bytes();
        }
        cairo::ImageSurface::create_for_data(
            bytes,
            cairo::Format::Rgb24,
            self.width,
            self.height,
            self.width * 4,
        )
    }

    /// Gives the height that the text takes.
    pub fn text(
        &mut self,
        font: &pango::Context,
        color: Color,
        area: Area,
        text: &str,
        how: Flow,
    ) -> i32 {
        let layout = layout(font, text, area.width);
        if how == Flow::Centered {
            layout.set_alignment(pango::Alignment::Center);
        }
        // Without the memory for it, the text is missing: a screen reader still has it.
        let _ = self.draw_text(&layout, color, (area.x, area.y));
        layout.pixel_size().1
    }

    fn draw_text(
        &mut self,
        layout: &pango::Layout,
        color: Color,
        (x, y): (i32, i32),
    ) -> Result<(), cairo::Error> {
        let mut surface = self.surface()?;
        let context = cairo::Context::new(&surface)?;
        let part = |shift: u32| f64::from(color >> shift & 0xff) / 255.0;
        context.set_source_rgb(part(16), part(8), part(0));
        context.move_to(x.into(), y.into());
        pangocairo::functions::show_layout(&context, layout);
        drop(context);
        surface.flush();
        let bytes = surface
            .data()
            .map_err(|_| cairo::Error::SurfaceTypeMismatch)?;
        for (pixel, bytes) in self.pixels.iter_mut().zip(bytes.as_chunks().0) {
            *pixel = u32::from_ne_bytes(*bytes) & 0xff_ffff;
        }
        Ok(())
    }

    /// Shows the picture on a screen whose points have `scale` pixels on a side.
    pub fn show(&self, target: &cairo::Context, scale: i32) -> Result<(), cairo::Error> {
        let surface = self.surface()?;
        surface.set_device_scale(scale.into(), scale.into());
        target.set_source_surface(&surface, 0.0, 0.0)?;
        target.source().set_filter(cairo::Filter::Nearest);
        target.paint()
    }
}

fn layout(font: &pango::Context, text: &str, width: i32) -> pango::Layout {
    let layout = pango::Layout::new(font);
    layout.set_text(text);
    // Long paths have no space.
    layout.set_wrap(pango::WrapMode::WordChar);
    layout.set_width(width.min(1 << 20) * pango::SCALE);
    layout
}

/// Width and height of a text that is cut to stay in a width.
pub fn measure(font: &pango::Context, text: &str, width: i32) -> (i32, i32) {
    layout(font, text, width).pixel_size()
}
