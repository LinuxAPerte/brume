//! `brume-servo <width> <height>`: reads a page on its input, and writes its picture on its output, 4 bytes per point.
//! It first starts itself again, enclosed: neither the page nor the engine ever runs outside of the walls.

use std::io::{Read, Write, stdin, stdout};

use brume_servo::{enclosure, page};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let sizes: Vec<u32> = std::env::args()
        .skip(1)
        .map(|size| size.parse())
        .collect::<Result<_, _>>()?;
    let [width @ 1..=8192, height @ 1..=8192] = sizes[..] else {
        return Err("two sizes are expected, from 1 to 8192".into());
    };
    let Some(desk) = enclosure::desk() else {
        std::process::exit(enclosure::start_enclosed()?);
    };
    enclosure::enter(&desk)?;
    let mut page = Vec::new();
    stdin().read_to_end(&mut page)?;
    let drawn = page::draw(page, width, height)?;
    eprintln!("title: {}", drawn.title);
    for address in drawn.refused {
        eprintln!("refused: {address}");
    }
    stdout().write_all(drawn.image.as_raw())?;
    Ok(())
}
