//! The light letters of the system are drawn heavier than their shape, and the dark ones hardly. The engine does the
//! same for the pages, in `SkMaskGamma.cpp` of Skia.

use crate::theme::{Color, parts};

/// What is drawn of a letter for each amount of a pixel that it covers.
pub type Ramp = [u8; 256];

/// The shape as it is.
pub static PLAIN: Ramp = plain();

/// Those that give the nearest letters to the ones of the pages, in the light and in the dark.
const CONTRAST: f64 = 1.4;
const GAMMA: f64 = 2.5;

const fn plain() -> Ramp {
    let mut ramp = [0; 256];
    let mut place = 0;
    while place < 256 {
        ramp[place] = place as u8;
        place += 1;
    }
    ramp
}

/// For letters of this colour, on what is probably its opposite.
pub fn of(color: Color) -> Ramp {
    let [red, green, blue] = parts(color).map(|part| part.powf(GAMMA));
    let ink = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
    let seen = ink.powf(1.0 / GAMMA);
    let behind = 1.0 - seen;
    let paper = behind.powf(GAMMA);
    let contrast = CONTRAST * paper;
    std::array::from_fn(|covered| {
        let covered = covered as f64 / 255.0;
        let covered = (covered + (1.0 - covered) * contrast * covered).min(1.0);
        let mixed = (ink * covered + paper * (1.0 - covered)).powf(1.0 / GAMMA);
        let drawn = if (seen - behind).abs() < 1.0 / 256.0 {
            covered
        } else {
            (mixed - behind) / (seen - behind)
        };
        (drawn * 255.0).round() as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_letters_are_the_heaviest() {
        let (dark, light) = (of(0xff1a_1c20), of(0xfff3_f4f6));
        assert!(light[128] > dark[128] && light[128] > PLAIN[128]);
        for ramp in [dark, light, of(0xff80_8080), of(0xff00_0000)] {
            assert_eq!((ramp[0], ramp[255]), (0, 255));
            assert!(ramp.is_sorted());
        }
    }
}
