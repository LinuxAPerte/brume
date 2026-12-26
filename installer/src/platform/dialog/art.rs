//! The drawings of the interface of Brume, prepared by `build/art.rs`.

pub struct Drawing {
    pub width: i32,
    pub height: i32,
    /// Alpha, red, green and blue, from the highest byte.
    pub colors: &'static [u32],
    /// Milliseconds of each frame.
    pub delays: &'static [u32],
    /// The frame to show when nothing moves. A stroke that is being drawn starts almost empty.
    pub still: usize,
    /// The number of the colour of each pixel, one frame after the other.
    pub pixels: &'static [u8],
}

/// Strength of the 12 by 12 cells, from 0 to 2.
pub type Icon = [u8; 144];

/// Cells on a side of an icon.
pub const ICON_SIDE: i32 = 12;

include!(concat!(env!("OUT_DIR"), "/art.rs"));

impl Drawing {
    /// The frame shown after this time. The drawing starts again after its last one. Without a time, nothing moves.
    pub fn frame(&self, elapsed: Option<u32>) -> usize {
        let length: u32 = self.delays.iter().sum();
        let Some(mut rest) = elapsed.and_then(|elapsed| elapsed.checked_rem(length)) else {
            return self.still;
        };
        self.delays
            .iter()
            .position(|&delay| {
                let is_shown = rest < delay;
                rest = rest.saturating_sub(delay);
                is_shown
            })
            .unwrap_or_default()
    }

    /// The colours of a frame, line after line.
    pub fn colors_of(&self, frame: usize) -> impl Iterator<Item = u32> {
        let size = (self.width * self.height) as usize;
        let pixels = self.pixels.iter().skip(frame * size).take(size);
        pixels.map(|&number| self.colors[usize::from(number)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawing_turns_in_a_loop() {
        let last = TRAIT_IDLE.delays.len() - 1;
        let length: u32 = TRAIT_IDLE.delays.iter().sum();
        assert_eq!(TRAIT_IDLE.frame(Some(0)), 0);
        assert_eq!(TRAIT_IDLE.frame(Some(TRAIT_IDLE.delays[0])), 1);
        assert_eq!(TRAIT_IDLE.frame(Some(length - 1)), last);
        assert_eq!(TRAIT_IDLE.frame(Some(length)), 0);
        assert_eq!(COAST_DAY.frame(Some(1234)), 0);
    }

    /// The first frame of the stroke that goes to and fro is almost empty.
    #[test]
    fn a_still_drawing_is_whole() {
        let filled = |frame| {
            TRAIT_LOADING
                .colors_of(frame)
                .filter(|&color| color != 0)
                .count()
        };
        let still = TRAIT_LOADING.frame(None);
        assert!((0..TRAIT_LOADING.delays.len()).all(|frame| filled(frame) <= filled(still)));
    }

    #[test]
    fn every_frame_is_whole() {
        for drawing in [&TRAIT_IDLE, &TRAIT_ERROR, &COAST_DAY, &COAST_NIGHT] {
            let size = (drawing.width * drawing.height) as usize;
            assert_eq!(drawing.pixels.len(), size * drawing.delays.len());
            for frame in 0..drawing.delays.len() {
                assert_eq!(drawing.colors_of(frame).count(), size);
                assert!(drawing.colors_of(frame).any(|color| color >> 24 == 0xff));
            }
        }
    }
}
